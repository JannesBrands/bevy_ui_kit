//! Wheel selection adapter: paint/selection state of one drum.
//!
//! Since WP-3 the wheel offset is owned by the foundation scroll stack:
//! every spawned wheel root is a foundation `ScrollView` carrying
//! `ScrollViewState`/`ScrollPosition` (pixels) plus a `FixedExtentSnap`
//! policy.
//!
//! The foundation sync pass steps drags, wheel notches, flings, and
//! programmatic animations there (Flutter
//! `ListWheelScrollView`/`FixedExtentScrollPhysics`,
//! `cupertino/picker.dart:356-373`).
//!
//! This type is the Cupertino paint and selection adapter on top of that
//! owner: it caches the pixel offset mirrored from `ScrollViewState`,
//! derives the selected representative index, and carries the cylindrical
//! paint parameters consumed by `wheel_paint.rs`.
//!
//! The mutating helpers (`drag_by`, `end_drag`, `tick`, …) remain for
//! detached, headless use of a bare `CupertinoWheelState` with no ECS
//! scroll components around it.
//!
//! They delegate every physics decision to an internal foundation
//! `FixedExtentSnap` mirror (no local phase machine), and the ECS sync
//! pass overwrites the mirror from the entity's real
//! `FixedExtentSnap`/`ScrollViewState` every frame.
//!
//! Hosts driving a spawned wheel must write the foundation components (or
//! the `jump_picker_to_item`/`animate_picker_to_item` helpers in
//! `picker.rs`), never the detached helpers.

use super::{
    Component, CupertinoChangeReportingBehavior, CupertinoPickerChanged, CupertinoWheelMotionPhase,
    DEFAULT_ITEM_EXTENT, DEFAULT_VISIBLE_ITEMS, EasingCurve, Entity, OVER_AND_UNDER_CENTER_OPACITY,
    PICKER_SQUEEZE, TimedCurve, WHEEL_DIAMETER_RATIO, WHEEL_MAX_DT_SECS,
    WHEEL_MAX_VELOCITY_PX_PER_SEC, WHEEL_PERSPECTIVE, WHEEL_POOL_BUFFER_SLOTS,
    WHEEL_TAP_TO_ITEM_DURATION_SECS, f32_to_i64, f32_to_usize, u32_to_f32, usize_to_f32,
};
use std::sync::Arc;

use bevy::math::Vec2;
use bevy_ui_foundation::numeric::{finite_or, positive_or};
use bevy_ui_foundation::{FixedExtentSnap, ScrollPhysics, ScrollViewState, Tolerance};

/// Lazily generated row labels of a wheel (CUP-14).
///
/// Computes the label of one representative index on demand, mirroring Flutter's
/// `IndexedWidgetBuilder` (`cupertino/picker.dart`) instead of materializing a `Vec<String>` for
/// every row of a multi-million-row column.
///
/// Wrapped so [`CupertinoWheelState`] keeps its `Debug`/`Clone`/`PartialEq` derives (equality is
/// allocation identity, like the date picker's predicate `Arc`).
#[derive(Clone)]
pub(super) struct WheelLabelProvider(Arc<dyn Fn(usize) -> String + Send + Sync + 'static>);

impl WheelLabelProvider {
    /// Wraps a label-generating closure.
    pub(super) fn new(build_label: impl Fn(usize) -> String + Send + Sync + 'static) -> Self {
        Self(Arc::new(build_label))
    }

    /// Label of representative `index`.
    fn label_at(&self, index: usize) -> String {
        (self.0)(index)
    }
}

impl std::fmt::Debug for WheelLabelProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WheelLabelProvider(..)")
    }
}

impl PartialEq for WheelLabelProvider {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

// ── Wheel state ───────────────────────────────────────────────────────────

/// Paint/selection adapter of one wheel drum.
///
/// The continuous scroll offset lives in pixels on the entity's foundation
/// `ScrollViewState`/`ScrollPosition`; [`Self::offset`] derives the fractional item index from
/// that mirror (`offset_px / item_extent`, representative-wrapped when looping).
///
/// [`Self::selected_index`] is the representative item nearest the offset, exactly like
/// Flutter's `FixedExtentScrollController` (`widgets/list_wheel_scroll_view.dart:408-425`).
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "wheel flags are independent Flutter paint/input parameters (looping/dragging/enabled/magnifier)"
)]
pub struct CupertinoWheelState {
    pub(super) item_count: usize,
    /// Domain index sitting at pixel offset `0` (CUP-04 rebase
    /// pivot, mirrored from the entity's `FixedExtentSnap`): the
    /// medium date column pivots onto its spawn selection so live
    /// pixel offsets stay small (`f32`-precise) instead of sitting
    /// ≈140M px from the first representable day. `0` for every
    /// bounded wheel.
    pub(super) index_offset: i64,
    /// Whether the snap policy is unbounded (`total_count: None`):
    /// domain bounds then come from the label provider (rows
    /// outside the domain paint empty) plus the owner's
    /// settle-time clamp, never from a materialized extent. Only
    /// the medium date column spawns unbounded.
    pub(super) unbounded: bool,
    /// Central label source of the slot pool: slot `s` paints
    /// `labels[logical_index(anchor + s)]` (see [`Self::slot_pool_anchor`]),
    /// so a wheel with hundreds of rows (the unbounded date column)
    /// materializes only the visible pool of row entities. Populated by
    /// the picker spawns; a bare [`Self::new`] wheel carries no labels
    /// and its pool slots keep whatever label they were spawned with.
    pub(super) labels: Vec<String>,
    /// Lazy label source (CUP-14) used instead of `labels` when set:
    /// the date picker's medium/year columns generate only their
    /// pool-window labels through it, so a column with millions of
    /// rows materializes no `Vec<String>`.
    pub(super) label_provider: Option<WheelLabelProvider>,
    /// Per-row screen-reader labels parallel to `labels` (WP-12 C33);
    /// empty means "announce the painted label".
    pub(super) semantics_labels: Vec<String>,
    pub(super) item_extent: f32,
    /// Visible slot count hint (slot-pool sizing only since WP-3/C25:
    /// the drum height itself comes from the measured parent extent
    /// whenever layout has run, then the explicit height override,
    /// then `item_extent * visible_items`).
    pub(super) visible_items: u32,
    squeeze: f32,
    diameter_ratio: f32,
    perspective: f32,
    magnification: f32,
    off_axis_factor: f32,
    use_magnifier: bool,
    over_and_under_center_opacity: f32,
    change_reporting_behavior: CupertinoChangeReportingBehavior,
    reported_index: usize,
    /// Explicit drum height override (`None` keeps the slot-count
    /// default); a measured parent extent wins over it (C25).
    height_px: Option<f32>,
    /// Drum height measured from the laid-out `ComputedNode` extent by
    /// the selection sync (C25: a 150 dp parent centres at 75 dp),
    /// `None` until layout produced a usable size.
    pub(super) measured_height_px: Option<f32>,
    /// Spawn-time column width hint in logical pixels for the
    /// off-axis paint origin before layout measures the column
    /// (plain picker `.width(..)`, date/timer column share).
    pub(super) width_hint_px: Option<f32>,
    /// Pixel offset mirrored from the owning `ScrollViewState`
    /// (standalone wheels mirror their internal snap instead).
    pub(super) offset_px: f32,
    /// Latest scroll velocity in logical pixels per second, positive
    /// towards the end of the content (foundation convention).
    pub(super) velocity_px: f32,
    pub(super) selected_index: usize,
    pub(super) looping: bool,
    pub(super) dragging: bool,
    pub(super) enabled: bool,
    /// Motion phase cache, refreshed by the selection sync from the
    /// foundation animation/snap state (both snap settle flights —
    /// spring and exact-landing friction — report as
    /// `SpringSettle`; the foundation policy does not expose which
    /// trajectory it picked).
    pub(super) phase: CupertinoWheelMotionPhase,
    /// Whether the previous synced frame was moving (settle-edge
    /// detection for `OnScrollEnd` reporting and date normalization).
    pub(super) was_moving: bool,
    /// Tap-to-scroll haptic suppression (C33): selection crossings
    /// during a tap animation still report, but never tick.
    pub(super) suppress_haptics: bool,
    /// Detached-headless snap mirror (see the module docs); the ECS
    /// entity's own `FixedExtentSnap` component is the live policy.
    snap: FixedExtentSnap,
    /// Detached-headless timed scroll (tap-to-item / programmatic),
    /// in pixels. In ECS the `ScrollViewState` animation owns this.
    timed: Option<TimedCurve>,
}

impl Default for CupertinoWheelState {
    fn default() -> Self {
        Self::new(0, DEFAULT_ITEM_EXTENT)
    }
}

impl CupertinoWheelState {
    /// Creates a wheel with `item_count` rows of `item_extent` logical pixels.
    ///
    /// Non-finite or non-positive extents fall back to [`DEFAULT_ITEM_EXTENT`].
    #[must_use]
    pub const fn new(item_count: usize, item_extent: f32) -> Self {
        let item_extent = positive_or(item_extent, DEFAULT_ITEM_EXTENT);
        Self {
            item_count,
            index_offset: 0,
            unbounded: false,
            labels: Vec::new(),
            label_provider: None,
            semantics_labels: Vec::new(),
            item_extent,
            visible_items: DEFAULT_VISIBLE_ITEMS,
            squeeze: PICKER_SQUEEZE,
            diameter_ratio: WHEEL_DIAMETER_RATIO,
            perspective: WHEEL_PERSPECTIVE,
            magnification: 1.0,
            off_axis_factor: 0.0,
            use_magnifier: false,
            over_and_under_center_opacity: OVER_AND_UNDER_CENTER_OPACITY,
            change_reporting_behavior: CupertinoChangeReportingBehavior::OnScrollUpdate,
            reported_index: 0,
            height_px: None,
            measured_height_px: None,
            width_hint_px: None,
            offset_px: 0.0,
            velocity_px: 0.0,
            selected_index: 0,
            looping: false,
            dragging: false,
            enabled: true,
            phase: CupertinoWheelMotionPhase::Idle,
            was_moving: false,
            suppress_haptics: false,
            snap: FixedExtentSnap::bounded(item_extent, item_count),
            timed: None,
        }
    }

    /// Rebuilds the detached snap mirror from the current geometry
    /// configuration, seeded at the current pixel offset.
    const fn refresh_snap(&mut self) {
        self.snap = if self.unbounded {
            FixedExtentSnap::new(self.item_extent)
        } else {
            FixedExtentSnap::bounded(self.item_extent, self.item_count)
        }
        .with_index_offset(self.index_offset)
        .with_looping(self.looping)
        .with_enabled(self.enabled);
        self.snap.last_offset = self.offset_px;
    }

    /// Sets the domain index at pixel offset `0` (CUP-04 rebase
    /// pivot; see the field docs). Set before
    /// [`Self::with_initial_index`] so the pixel offset rebases
    /// onto the selection.
    #[must_use]
    pub(super) const fn with_index_offset(mut self, index_offset: i64) -> Self {
        self.index_offset = index_offset;
        self.refresh_snap();
        self
    }

    /// Marks the snap policy unbounded (CUP-04; see the field
    /// docs). The domain row count stays in [`Self::item_count`]
    /// for label/domain mapping.
    #[must_use]
    pub(super) const fn with_unbounded(mut self, unbounded: bool) -> Self {
        self.unbounded = unbounded;
        self.refresh_snap();
        self
    }

    /// Domain index at pixel offset `0` (the CUP-04 rebase pivot).
    #[must_use]
    pub(super) const fn index_offset(&self) -> i64 {
        self.index_offset
    }

    /// Whether the snap policy runs unbounded (CUP-04).
    #[must_use]
    pub(super) const fn is_unbounded(&self) -> bool {
        self.unbounded
    }

    /// Pixel offset of domain `index` under the current pivot.
    fn px_for_domain(&self, index: usize) -> f32 {
        self.snap
            .offset_for_index(i64::try_from(index).unwrap_or(i64::MAX))
    }

    /// Smallest legal pixel offset of the domain range
    /// (`offset_for_index(0)`; negative on a rebased wheel).
    pub(super) fn pixel_min_offset(&self) -> f32 {
        if self.item_count == 0 {
            0.0
        } else {
            self.snap.offset_for_index(0)
        }
    }

    /// Largest legal pixel offset of the domain range
    /// (`offset_for_index(item_count - 1)`).
    pub(super) fn pixel_max_offset(&self) -> f32 {
        if self.item_count == 0 {
            0.0
        } else {
            self.snap
                .offset_for_index(i64::try_from(self.item_count - 1).unwrap_or(i64::MAX))
        }
    }

    /// Foundation snap policy mirror of this wheel (`Copy`).
    #[must_use]
    pub(super) const fn snap_mirror(&self) -> FixedExtentSnap {
        self.snap
    }

    /// Mirrors a foundation scroll snapshot into the adapter caches.
    ///
    /// Called every frame by the selection sync: the entity's
    /// `ScrollViewState` offset/velocity and `FixedExtentSnap` policy
    /// are the single writers, this only caches their projection.
    pub(super) fn apply_scroll_snapshot(
        &mut self,
        state: &ScrollViewState,
        snap: &FixedExtentSnap,
        dragging: bool,
    ) {
        if state.offset.y.is_finite() {
            self.offset_px = state.offset.y;
        }
        self.velocity_px = finite_or(state.scroll_velocity.y, 0.0);
        self.dragging = dragging;
        self.snap = *snap;
        self.snap.last_offset = self.offset_px;
        // The entity policy is the live pivot/boundedness (CUP-04):
        // keep the adapter mirrors in step even if a host edited
        // the snap component directly.
        self.index_offset = snap.index_offset;
        self.unbounded = snap.total_count.is_none();
        self.timed = None;
        if let Some(selected) = snap.selected_index(self.offset_px) {
            let index = usize::try_from(selected).unwrap_or_default();
            // An unbounded policy reports logical indices past the
            // domain ends; the adapter selection stays inside the
            // domain (the settle clamp animates the offset back).
            self.selected_index = if !self.looping && self.item_count > 0 {
                index.min(self.item_count - 1)
            } else {
                index
            };
        }
        self.phase = if state.is_animating() {
            CupertinoWheelMotionPhase::TimedScroll
        } else if snap.snapping_target().is_some() {
            CupertinoWheelMotionPhase::SpringSettle
        } else {
            CupertinoWheelMotionPhase::Idle
        };
    }

    /// Whether selection-change haptics are currently suppressed
    /// (tap-to-scroll flight, C33).
    #[must_use]
    pub(super) const fn suppresses_haptics(&self) -> bool {
        self.suppress_haptics
    }

    /// Sets or clears tap-to-scroll haptic suppression (C33).
    pub(super) const fn set_suppress_haptics(&mut self, suppress: bool) {
        self.suppress_haptics = suppress;
    }

    /// Measured drum height from layout, when known (C25).
    #[must_use]
    pub(super) const fn measured_height_px(&self) -> Option<f32> {
        self.measured_height_px
    }

    /// Records the drum height measured from the laid-out node (C25).
    pub(super) const fn set_measured_height_px(&mut self, height: Option<f32>) {
        self.measured_height_px = height;
    }

    /// Column width used by the off-axis paint origin: the measured
    /// width when layout provided one, else the spawn-time hint.
    #[must_use]
    pub(super) fn paint_width_px(&self, measured_width_px: Option<f32>) -> f32 {
        match measured_width_px {
            Some(width) if width.is_finite() && width > 0.0 => width,
            _ => self.width_hint_px.unwrap_or(0.0),
        }
    }

    /// Enables or disables endless wraparound while scrolling.
    #[must_use]
    pub const fn with_looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self.refresh_snap();
        self
    }

    /// Sets the number of visible item slots; the count is normalized to an odd
    /// number in `1..=101`. Since WP-3 this is only the slot-pool sizing
    /// hint — the drum height follows the measured parent extent (C25).
    #[must_use]
    pub fn with_visible_items(mut self, visible_items: u32) -> Self {
        self.visible_items = normalize_visible_items(visible_items);
        self
    }

    /// Sets the wheel squeeze (Flutter's `squeeze`): how strongly the
    /// cylindrical projection compresses off-centre rows. Non-positive or
    /// non-finite values fall back to [`PICKER_SQUEEZE`].
    #[must_use]
    pub const fn with_squeeze(mut self, squeeze: f32) -> Self {
        self.squeeze = positive_or(squeeze, PICKER_SQUEEZE);
        self
    }

    /// Wheel squeeze factor.
    #[must_use]
    pub const fn squeeze(&self) -> f32 {
        self.squeeze
    }

    /// Sets the cylinder diameter ratio (Flutter's `diameterRatio`,
    /// default [`WHEEL_DIAMETER_RATIO`] 1.07); non-positive or
    /// non-finite values fall back to the default.
    #[must_use]
    pub const fn with_diameter_ratio(mut self, diameter_ratio: f32) -> Self {
        self.diameter_ratio = positive_or(diameter_ratio, WHEEL_DIAMETER_RATIO);
        self
    }

    /// Cylinder diameter ratio.
    #[must_use]
    pub const fn diameter_ratio(&self) -> f32 {
        self.diameter_ratio
    }

    /// Sets the perspective strength of the simplified cylindrical
    /// paint projection (Flutter `perspective`, default
    /// [`WHEEL_PERSPECTIVE`] `0.003`, asserted `0 < perspective <= 0.01`
    /// in `list_wheel_scroll_view.dart:613-614`). Non-finite values
    /// fall back to the default; finite values clamp into the range.
    #[must_use]
    pub const fn with_perspective(mut self, perspective: f32) -> Self {
        self.perspective = if perspective.is_finite() {
            perspective.clamp(0.0, 0.01)
        } else {
            WHEEL_PERSPECTIVE
        };
        self
    }

    /// Perspective strength of the paint projection.
    #[must_use]
    pub const fn perspective(&self) -> f32 {
        self.perspective
    }

    /// Sets the magnifier zoom (Flutter's `magnification`, default
    /// `1.0`; date/timer wheels use `2.35 / 2.1`). Non-positive or
    /// non-finite values fall back to `1.0`.
    #[must_use]
    pub const fn with_magnification(mut self, magnification: f32) -> Self {
        self.magnification = positive_or(magnification, 1.0);
        self
    }

    /// Magnifier zoom factor.
    #[must_use]
    pub const fn magnification(&self) -> f32 {
        self.magnification
    }

    /// Sets whether the centred row is zoomed by
    /// [`Self::magnification`] (Flutter's `useMagnifier`; date/timer
    /// wheels enable it, a plain picker defaults to off).
    #[must_use]
    pub const fn with_use_magnifier(mut self, use_magnifier: bool) -> Self {
        self.use_magnifier = use_magnifier;
        self
    }

    /// Whether the centred row is magnified.
    #[must_use]
    pub const fn use_magnifier(&self) -> bool {
        self.use_magnifier
    }

    /// Sets the opacity of the rows above and under the centred row
    /// (Flutter's `overAndUnderCenterOpacity` on
    /// `RenderListWheelViewport`, default
    /// [`OVER_AND_UNDER_CENTER_OPACITY`]). Values clamp to `0.0..=1.0`;
    /// non-finite values fall back to the default.
    #[must_use]
    pub const fn with_over_and_under_center_opacity(mut self, opacity: f32) -> Self {
        self.over_and_under_center_opacity = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            OVER_AND_UNDER_CENTER_OPACITY
        };
        self
    }

    /// Opacity of the rows above and under the centred row.
    #[must_use]
    pub const fn over_and_under_center_opacity(&self) -> f32 {
        self.over_and_under_center_opacity
    }

    /// Whether the wheel paints through Flutter's magnifier split
    /// (`_paintChildWithMagnifier`,
    /// `list_wheel_viewport.dart:888`): taken when the magnifier is on
    /// OR the centre opacity is below 1 — so a default
    /// `CupertinoPicker` (magnifier off, opacity 0.447) splits rows at
    /// the band edges too, while opacity 1 without the magnifier
    /// paints whole cylindrical rows.
    #[must_use]
    pub const fn splits_at_band(&self) -> bool {
        self.use_magnifier || self.over_and_under_center_opacity < 1.0
    }

    /// Sets the horizontal offset of the projection/magnifier centre
    /// as a fraction of the wheel width (Flutter's `offAxisFraction`,
    /// default `0.0` = centred; date columns use `±0.45`, timer
    /// columns `(i - 1) * 0.3`, `date_picker.dart:1277-1281`).
    ///
    /// The paint sync applies it as an origin shift computed from the
    /// measured column width (C26): the rotation/magnifier origin
    /// sits at `width * (0.5 - off_axis_fraction)`
    /// (`list_wheel_viewport.dart:1029-1047`).
    #[must_use]
    pub const fn with_off_axis_factor(mut self, off_axis_factor: f32) -> Self {
        self.off_axis_factor = if off_axis_factor.is_finite() {
            off_axis_factor.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Magnifier/projector centre offset fraction.
    #[must_use]
    pub const fn off_axis_factor(&self) -> f32 {
        self.off_axis_factor
    }

    /// Sets when selection changes are reported (Flutter's
    /// `changeReportingBehavior`); default `OnScrollUpdate`.
    #[must_use]
    pub const fn with_change_reporting_behavior(
        mut self,
        behavior: CupertinoChangeReportingBehavior,
    ) -> Self {
        self.change_reporting_behavior = behavior;
        self
    }

    /// When selection changes are reported.
    #[must_use]
    pub const fn change_reporting_behavior(&self) -> CupertinoChangeReportingBehavior {
        self.change_reporting_behavior
    }

    /// Index last reported to the owning widget (the settle-report
    /// baseline for `OnScrollEnd`).
    #[must_use]
    pub const fn reported_index(&self) -> usize {
        self.reported_index
    }

    /// Marks `index` as reported (called by the reporting paths after
    /// emitting, so an `OnScrollEnd` wheel never double-reports).
    pub const fn mark_reported(&mut self, index: usize) {
        self.reported_index = index;
    }

    /// Takes the once-at-settle report for `OnScrollEnd` wheels:
    /// `Some(selected)` exactly when settled idle off-drag on an index
    /// that was never reported, clearing the pending mark.
    pub fn take_settle_report(&mut self) -> Option<usize> {
        if self.change_reporting_behavior == CupertinoChangeReportingBehavior::OnScrollEnd
            && self.phase == CupertinoWheelMotionPhase::Idle
            && !self.dragging
            && self.selected_index != self.reported_index
        {
            let index = self.selected_index;
            self.reported_index = index;
            Some(index)
        } else {
            None
        }
    }

    /// Overrides the drum height; without it the height is
    /// `item_extent * visible_items`. A measured parent extent (C25)
    /// wins over this override once layout has run.
    #[must_use]
    pub fn with_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.height_px = Some(height);
        }
        self
    }

    /// Selects the initial item, clamped into the item range.
    #[must_use]
    pub fn with_initial_index(mut self, index: usize) -> Self {
        self.selected_index = self.clamp_index(index);
        self.reported_index = self.selected_index;
        self.offset_px = self.px_for_domain(self.selected_index);
        self.snap.last_offset = self.offset_px;
        self
    }

    /// Sets the central row labels the slot pool paints from and adopts
    /// their count as the item count (clamping the current selection
    /// into the new range). The picker spawns populate this; a wheel
    /// built with [`Self::new`] alone stays label-less.
    #[must_use]
    pub fn with_labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.labels = labels.into_iter().map(Into::into).collect();
        self.label_provider = None;
        self.item_count = self.labels.len();
        self.selected_index = self.clamp_index(self.selected_index);
        self.reported_index = self.selected_index;
        self.offset_px = self.px_for_domain(self.selected_index);
        self.refresh_snap();
        self
    }

    /// Installs the lazy label source (CUP-14) or the materialized
    /// `labels`, keeping the item count in sync: a provider keeps
    /// the count the wheel was constructed with (its rows are
    /// generated, not stored), materialized labels adopt their
    /// length. The selection clamps into the new range.
    pub(super) fn set_label_source(
        &mut self,
        labels: &[String],
        provider: Option<WheelLabelProvider>,
    ) {
        if let Some(provider) = provider {
            self.labels.clear();
            self.label_provider = Some(provider);
        } else {
            self.labels = labels.to_vec();
            self.label_provider = None;
            self.item_count = self.labels.len();
        }
        self.selected_index = self.clamp_index(self.selected_index);
        self.reported_index = self.selected_index;
        self.offset_px = self.px_for_domain(self.selected_index);
        self.refresh_snap();
    }

    /// Central row labels, parallel to the item indices.
    #[must_use]
    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// Label of row `index`, if the wheel carries central labels.
    ///
    /// Materialized labels only: a lazily generated wheel (see
    /// [`Self::label_string_at`]) reports `None` here because its
    /// labels are computed per row, not stored.
    #[must_use]
    pub fn label_at(&self, index: usize) -> Option<&str> {
        self.labels.get(index).map(String::as_str)
    }

    /// Owned label of row `index`, from the lazy provider or the
    /// materialized labels (CUP-14 pool painting): `None` when the
    /// wheel carries no label source or `index` is out of range.
    #[must_use]
    pub fn label_string_at(&self, index: usize) -> Option<String> {
        self.label_provider.as_ref().map_or_else(
            || self.labels.get(index).cloned(),
            |provider| {
                if index >= self.item_count {
                    None
                } else {
                    Some(provider.label_at(index))
                }
            },
        )
    }

    /// Label of the currently selected row.
    #[must_use]
    pub fn selected_label(&self) -> Option<&str> {
        self.label_at(self.selected_index)
    }

    /// Owned screen-reader label of row `index`: its per-row semantics
    /// label when one was supplied, else its painted label (lazy
    /// providers included).
    #[must_use]
    pub fn semantics_label_value_at(&self, index: usize) -> Option<String> {
        self.semantics_label_at(index)
            .map(str::to_owned)
            .or_else(|| self.label_string_at(index))
    }

    /// `(previous, next)` screen-reader labels around the selected row
    /// (Flutter `_RenderCupertinoPickerSemantics.decreasedValue` /
    /// `increasedValue`, `picker.dart:571-591`). A looping wheel wraps
    /// to the last/first row; a bounded or unbounded wheel has no
    /// neighbour past an end; labels with no source are omitted.
    #[must_use]
    pub fn neighbor_semantics_labels(&self) -> (Option<String>, Option<String>) {
        let count = self.item_count;
        if count == 0 {
            return (None, None);
        }
        let selected = self.selected_index.min(count - 1);
        let previous = if self.looping {
            Some((selected + count - 1) % count)
        } else {
            selected.checked_sub(1)
        };
        let next = if self.looping {
            Some((selected + 1) % count)
        } else if selected + 1 < count {
            Some(selected + 1)
        } else {
            None
        };
        (
            previous.and_then(|index| self.semantics_label_value_at(index)),
            next.and_then(|index| self.semantics_label_value_at(index)),
        )
    }

    /// Sets the per-row screen-reader labels (parallel to
    /// [`Self::with_labels`]); rows without one announce their
    /// painted label.
    #[must_use]
    pub fn with_semantics_labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.semantics_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Screen-reader label of row `index`, if the wheel carries
    /// semantics labels for it.
    #[must_use]
    pub fn semantics_label_at(&self, index: usize) -> Option<&str> {
        self.semantics_labels.get(index).map(String::as_str)
    }

    /// Screen-reader value of the currently selected row: its
    /// semantics label, falling back to the painted label.
    #[must_use]
    pub fn selected_semantics_label(&self) -> Option<&str> {
        self.semantics_label_at(self.selected_index)
            .or_else(|| self.selected_label())
    }

    /// Number of row entities the virtualized slot pool materializes.
    ///
    /// The pool spans the larger of the visible-slot count and the drum height in slots
    /// (`ceil(drum_height / item_extent)`), plus `WHEEL_POOL_BUFFER_SLOTS` on each side.
    ///
    /// It then caps at the item count for bounded wheels (a 3-row wheel spawns 3 rows, as
    /// before) and at three laps for looping wheels (a wrapping wheel still shows real
    /// neighbours, but never more than the pool needs). The default drum (7 visible slots)
    /// therefore spawns 11 rows regardless of the label count.
    #[must_use]
    pub fn slot_pool_size(&self) -> usize {
        let count = self.item_count;
        if count == 0 {
            return 0;
        }
        let buffer = WHEEL_POOL_BUFFER_SLOTS.saturating_mul(2);
        let by_visible = usize::try_from(self.visible_items)
            .unwrap_or(usize::MAX)
            .saturating_add(buffer);
        let height_slots = (self.drum_height() / self.item_extent).ceil();
        let by_height = f32_to_usize(height_slots).saturating_add(buffer);
        let mut desired = by_visible.max(by_height);
        // Keep the pool odd so a centre slot always exists; the caps
        // below may still shrink it to an even lap count for tiny
        // looping wheels, exactly like the previous tripled column.
        if desired.is_multiple_of(2) {
            desired = desired.saturating_add(1);
        }
        if self.unbounded {
            // CUP-04: no finite lap to cap against (and none
            // needed — `desired` is the visible window + buffers).
            desired
        } else if self.looping {
            desired.min(count.saturating_mul(3))
        } else {
            desired.min(count)
        }
    }

    /// Unwrapped (representative) index painted by pool slot 0 for the
    /// current representative fractional offset.
    ///
    /// The window is centred on the rounded representative offset
    /// and, for bounded wheels, clamped into
    /// `0..=item_count - pool_size` so every slot maps inside the
    /// data range (the drum simply shows the nearest rows at the
    /// ends, as the full column did). Looping wheels keep the
    /// unclamped window; slot indices wrap modulo the item count.
    #[must_use]
    pub(super) fn slot_pool_anchor(&self, pool_size: usize) -> i64 {
        if pool_size == 0 || self.item_count == 0 {
            return 0;
        }
        let half = i64::try_from(pool_size / 2).unwrap_or(i64::MAX);
        // Round in pivot-relative space: the domain index can sit
        // millions of rows from zero, where an `f32` domain fraction
        // would quantize the sub-item part away (CUP-04).
        let wanted = self
            .index_offset
            .saturating_add(f32_to_i64(self.relative_offset_items().round()))
            .saturating_sub(half);
        if self.looping || self.unbounded {
            wanted
        } else {
            let max_anchor =
                i64::try_from(self.item_count.saturating_sub(pool_size)).unwrap_or(i64::MAX);
            wanted.clamp(0, max_anchor.max(0))
        }
    }

    /// Logical row index painted by unwrapped pool index `unwrapped`:
    /// modulo the item count when looping, the index itself (bounded
    /// by the item range) otherwise.
    #[must_use]
    pub(super) fn pool_logical_index(&self, unwrapped: i64) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        if self.looping {
            let count = i64::try_from(self.item_count).unwrap_or(i64::MAX);
            usize::try_from(unwrapped.rem_euclid(count)).ok()
        } else {
            usize::try_from(unwrapped)
                .ok()
                .filter(|index| *index < self.item_count)
        }
    }

    /// Number of wheel rows.
    #[must_use]
    pub const fn item_count(&self) -> usize {
        self.item_count
    }

    /// Uniform row extent in logical pixels.
    #[must_use]
    pub const fn item_extent(&self) -> f32 {
        self.item_extent
    }

    /// Number of visible item slots (always odd). Slot-pool sizing
    /// hint only since WP-3 — see [`Self::drum_height`].
    #[must_use]
    pub const fn visible_items(&self) -> u32 {
        self.visible_items
    }

    /// Drum height in logical pixels: the measured parent extent
    /// when layout produced one (C25), else the explicit override,
    /// else `item_extent * visible_items`.
    #[must_use]
    pub fn drum_height(&self) -> f32 {
        match self.measured_height_px {
            Some(height) if height.is_finite() && height > 0.0 => height,
            _ => self
                .height_px
                .unwrap_or_else(|| self.item_extent * u32_to_f32(self.visible_items)),
        }
    }

    /// Raw pixel offset mirrored from the owning `ScrollViewState`
    /// (unwrapped; looping wheels may sit past one lap mid-flight).
    #[must_use]
    pub const fn offset_px(&self) -> f32 {
        self.offset_px
    }

    /// Continuous scroll offset in item units (representative):
    /// looping offsets wrap into `0..item_count`, bounded offsets
    /// clamp into `0..=item_count - 1`. Derived from the pixel
    /// offset (`pixels / itemExtent`), Flutter's
    /// `FixedExtentScrollController.offset` in item space.
    #[must_use]
    pub fn offset(&self) -> f32 {
        self.offset_items()
    }

    /// Representative fractional item index of the current offset,
    /// in domain-index space.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "domain fractions are computed in f64 so a rebased pivot (millions of rows) keeps its sub-item fraction; the final cast to the historical f32 return type is the documented lossy surface"
    )]
    pub fn offset_items(&self) -> f32 {
        if self.item_count == 0 {
            return 0.0;
        }
        let Some(item_extent) = self.valid_item_extent() else {
            return 0.0;
        };
        let fractional = f64::from(self.offset_px / item_extent) + self.index_offset as f64;
        let count = self.item_count as f64;
        if self.looping {
            fractional.rem_euclid(count) as f32
        } else if self.unbounded {
            fractional as f32
        } else {
            fractional.clamp(0.0, count - 1.0) as f32
        }
    }

    /// Pivot-relative fractional item index of the current offset
    /// (`offset_px / item_extent`, representative-wrapped when
    /// looping, clamped into the rebased pixel range when bounded,
    /// raw when unbounded): the paint/spawn arithmetic runs here so
    /// a rebased wheel keeps full `f32` precision near its pivot
    /// (CUP-04). Domain index = `index_offset + round(relative)`.
    #[must_use]
    pub(super) fn relative_offset_items(&self) -> f32 {
        if self.item_count == 0 {
            return 0.0;
        }
        let Some(item_extent) = self.valid_item_extent() else {
            return 0.0;
        };
        let fractional = self.offset_px / item_extent;
        if self.looping {
            fractional.rem_euclid(usize_to_f32(self.item_count))
        } else if self.unbounded {
            fractional
        } else {
            fractional.clamp(
                self.pixel_min_offset() / item_extent,
                self.pixel_max_offset() / item_extent,
            )
        }
    }

    /// Current momentum velocity in items per second.
    #[must_use]
    pub fn velocity(&self) -> f32 {
        let Some(item_extent) = self.valid_item_extent() else {
            return 0.0;
        };
        self.velocity_px / item_extent
    }

    /// The item extent when it can safely divide offsets: finite
    /// and strictly positive (CUP-05). A zero/negative extent would
    /// divide by zero (or flip signs), and a non-finite one would
    /// poison every derived offset with `NaN`/`inf`.
    fn valid_item_extent(&self) -> Option<f32> {
        (self.item_extent.is_finite() && self.item_extent > 0.0).then_some(self.item_extent)
    }

    /// Index of the item currently nearest the selection bar.
    #[must_use]
    pub const fn selected_index(&self) -> usize {
        self.selected_index
    }

    /// Returns `true` when scrolling wraps around.
    #[must_use]
    pub const fn looping(&self) -> bool {
        self.looping
    }

    /// Returns `true` while a pointer drag owns the wheel.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Returns `true` when the wheel accepts input.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Enables or disables the wheel; disabling drops momentum and drags.
    pub const fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.dragging = false;
            self.velocity_px = 0.0;
            self.timed = None;
            self.phase = CupertinoWheelMotionPhase::Idle;
        }
        self.refresh_snap();
    }

    /// Current motion phase (snap settle, timed scroll, or idle).
    /// Both foundation snap trajectories (spring and exact-landing
    /// friction) report as `SpringSettle` — see `Self::phase`.
    #[must_use]
    pub const fn motion_phase(&self) -> CupertinoWheelMotionPhase {
        self.phase
    }

    /// Returns `true` while a snap settle or timed scroll is running.
    #[must_use]
    pub const fn is_animating(&self) -> bool {
        !matches!(self.phase, CupertinoWheelMotionPhase::Idle)
    }

    /// Largest legal bounded pixel offset (pivot-relative:
    /// `offset_for_index(count - 1)`; `0` for an empty wheel, the
    /// historical `(count - 1) * extent` at pivot `0`).
    pub(super) fn max_offset_px(&self) -> f32 {
        self.pixel_max_offset()
    }

    /// Projected landing offset (items) the current ballistic velocity
    /// would reach under the foundation iOS friction projection
    /// (`FixedExtentSnap::projected_offset`, drag `0.135`), clamped to
    /// the item range for bounded wheels.
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "domain fractions are computed in f64 so a rebased pivot keeps its sub-item fraction; the final cast is the historical f32 surface"
    )]
    pub fn projected_landing_offset(&self) -> f32 {
        let landing_px = self.snap.projected_offset(self.offset_px, self.velocity_px);
        let items = f64::from(landing_px / self.item_extent) + self.index_offset as f64;
        if self.item_count == 0 {
            0.0
        } else if self.looping || self.unbounded {
            items as f32
        } else {
            items.clamp(0.0, self.item_count as f64 - 1.0) as f32
        }
    }

    /// Smoothly scrolls to `index` over the Cupertino tap-to-item timing
    /// (300 ms, `Curves.easeInOut`, `cupertino/picker.dart`).
    ///
    /// Detached-headless helper: on a spawned wheel the foundation
    /// `ScrollViewState` animation owns the flight — use
    /// `FixedExtentSnap::animate_to_item` (see `animate_picker_to_item`
    /// in `picker.rs`, which also sets the C33 haptic-suppression flag).
    pub fn animate_to_item(&mut self, index: usize) -> Option<usize> {
        self.animate_to_item_timed(
            index,
            WHEEL_TAP_TO_ITEM_DURATION_SECS,
            EasingCurve::EaseInOut,
        )
    }

    /// Smoothly scrolls to `index` over `duration_secs` with `curve`
    /// (detached-headless; see [`Self::animate_to_item`]).
    ///
    /// Looping wheels take the nearest equivalent copy of the target row, so
    /// tapping a visible neighbour never spins the long way around.
    pub fn animate_to_item_timed(
        &mut self,
        index: usize,
        duration_secs: f32,
        curve: EasingCurve,
    ) -> Option<usize> {
        if !self.enabled || self.item_count == 0 {
            return None;
        }
        self.dragging = false;
        self.velocity_px = 0.0;
        let target_px = self.px_for_domain(self.clamp_index(index));
        let target_px = self
            .snap
            .nearest_representative_offset(target_px, self.offset_px);
        self.timed = Some(TimedCurve::new(
            self.offset_px,
            target_px,
            duration_secs,
            curve,
        ));
        if self.timed.is_some_and(|timed| timed.is_complete()) {
            self.timed = None;
            self.offset_px = self.normalized_px(target_px);
            self.reset_snap_last_offset();
            self.phase = CupertinoWheelMotionPhase::Idle;
            return self.update_selected();
        }
        self.phase = CupertinoWheelMotionPhase::TimedScroll;
        None
    }

    /// Drags the wheel by `delta_px` (positive moves content down) and returns
    /// the new selected index when it changed.
    ///
    /// Detached-headless helper (see the module docs): spawned wheels
    /// scroll through the foundation drag observers instead.
    #[must_use]
    #[deprecated(
        note = "detached-headless mirror only; drive spawned wheels through the foundation ScrollViewState/FixedExtentSnap components"
    )]
    pub fn drag_by(&mut self, delta_px: f32) -> Option<usize> {
        if !self.enabled || self.item_count == 0 || !delta_px.is_finite() {
            return None;
        }
        self.dragging = true;
        self.velocity_px = 0.0;
        self.timed = None;
        self.phase = CupertinoWheelMotionPhase::Idle;
        self.offset_px = self.normalized_px(self.offset_px - delta_px);
        self.reset_snap_last_offset();
        self.update_selected()
    }

    /// Scrolls the wheel by `delta_px` without claiming a pointer drag;
    /// the caller usually snaps afterwards (detached-headless helper).
    #[deprecated(
        note = "detached-headless mirror only; drive spawned wheels through the foundation ScrollViewState/FixedExtentSnap components"
    )]
    pub fn scroll_by(&mut self, delta_px: f32) -> Option<usize> {
        if !self.enabled || self.item_count == 0 || !delta_px.is_finite() {
            return None;
        }
        self.velocity_px = 0.0;
        self.timed = None;
        self.phase = CupertinoWheelMotionPhase::Idle;
        self.offset_px = self.normalized_px(self.offset_px - delta_px);
        self.reset_snap_last_offset();
        self.update_selected()
    }

    /// Ends a drag, handing the release velocity (logical pixels per second,
    /// positive downwards) to the foundation snap policy
    /// (`FixedExtentScrollPhysics` scenarios 4/5): the settling item is
    /// projected through the iOS friction simulation and reached by the
    /// snap settle instead of teleporting. Call [`Self::tick`] (or
    /// [`Self::advance`] with Reduced Motion) to finish.
    #[must_use]
    #[deprecated(
        note = "detached-headless mirror only; drive spawned wheels through the foundation ScrollViewState/FixedExtentSnap components"
    )]
    pub fn end_drag(&mut self, velocity_px_per_s: f32) -> Option<usize> {
        if !self.enabled || self.item_count == 0 {
            self.dragging = false;
            self.phase = CupertinoWheelMotionPhase::Idle;
            return None;
        }
        self.dragging = false;
        self.velocity_px = if velocity_px_per_s.is_finite() {
            -velocity_px_per_s.clamp(
                -WHEEL_MAX_VELOCITY_PX_PER_SEC,
                WHEEL_MAX_VELOCITY_PX_PER_SEC,
            )
        } else {
            0.0
        };
        self.prime_settle();
        None
    }

    /// Starts the foundation snap settle for the current release velocity without advancing
    /// time (a zero-length step begins the settle exactly like the sync pass's first step).
    ///
    /// A release whose friction projection lands past an edge is scenarios 1–2 of
    /// `FixedExtentSnap`: Flutter leaves it to the parent ballistics
    /// (`BouncingScrollSimulation`), so the detached mirror reports the `Ballistic` phase.
    ///
    /// [`Self::advance_inner`] then coasts through the parent momentum until the projection
    /// re-enters the range and the snap takes over, exactly the foundation sync pass's
    /// deferral dance.
    fn prime_settle(&mut self) {
        let velocity = self.velocity_px;
        if self
            .snap
            .defers_to_parent_ballistics(self.offset_px, self.max_offset_px(), velocity)
        {
            self.snap.last_offset = self.offset_px;
            self.phase = CupertinoWheelMotionPhase::Ballistic;
            return;
        }
        self.offset_px = self.snap.step_with_velocity(
            0.0,
            self.offset_px,
            self.max_offset_px(),
            velocity,
            false,
        );
        self.phase = if self.snap.snapping_target().is_some() {
            CupertinoWheelMotionPhase::SpringSettle
        } else {
            CupertinoWheelMotionPhase::Idle
        };
    }

    /// Advances one parent-ballistic momentum step (the detached
    /// mirror of the foundation sync's deferred frames): a scratch
    /// `ScrollViewState` with this wheel's extents steps the
    /// `Bouncing` simulation from the current offset/velocity.
    /// Re-anchoring per tick is exact for the autonomous friction
    /// and spring legs, matching `advance_momentum`'s own contract.
    fn advance_parent_momentum(&mut self, dt_secs: f32) {
        let viewport = self.drum_height();
        let mut scratch = ScrollViewState::default();
        scratch.offset = Vec2::new(0.0, self.offset_px);
        scratch.scroll_velocity = Vec2::new(0.0, self.velocity_px);
        scratch.viewport_extent = Vec2::new(0.0, viewport);
        // Pivot-relative legal range (CUP-04): the scratch range
        // spans `pixel_min..=pixel_max`, so content is
        // `viewport + pixel_max` with the negative minimum carried
        // by `min_extent` (identical to the historical range at
        // pivot `0`).
        scratch.min_extent = Vec2::new(0.0, self.pixel_min_offset());
        scratch.content_extent = Vec2::new(0.0, viewport + self.max_offset_px());
        scratch.physics = ScrollPhysics::Bouncing;
        scratch.auto_measure = false;
        let _ = scratch.advance_momentum(dt_secs, false);
        self.offset_px = scratch.offset.y;
        self.velocity_px = scratch.scroll_velocity.y;
        self.snap.last_offset = self.offset_px;
    }

    /// Advances the current motion by `dt_secs` (detached-headless).
    /// Equivalent to [`Self::advance`] without Reduced Motion.
    #[must_use]
    #[deprecated(
        note = "detached-headless mirror only; spawned wheels are stepped by the foundation sync pass"
    )]
    pub fn tick(&mut self, dt_secs: f32) -> (Option<usize>, bool) {
        #[allow(deprecated, reason = "detached mirror forwarding to its own advance")]
        let result = self.advance(dt_secs, false);
        result
    }

    /// Advances the current motion phase by `dt_secs`
    /// (detached-headless; spawned wheels are stepped by the
    /// foundation sync pass).
    ///
    /// Timed scrolls evaluate their [`TimedCurve`]; snap settles step
    /// the internal `FixedExtentSnap`. With `reduced_motion` every
    /// phase snaps straight to its target item.
    ///
    /// Returns `(new_selected_index, offset_changed)`.
    #[must_use]
    #[deprecated(
        note = "detached-headless mirror only; spawned wheels are stepped by the foundation sync pass"
    )]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> (Option<usize>, bool) {
        let before_offset = self.offset_px;
        let selected = self.advance_inner(dt_secs, reduced_motion);
        let offset_changed = before_offset.total_cmp(&self.offset_px) != std::cmp::Ordering::Equal;
        (selected, offset_changed)
    }

    /// [`Self::advance`] body.
    fn advance_inner(&mut self, dt_secs: f32, reduced_motion: bool) -> Option<usize> {
        if !self.enabled || self.dragging || self.item_count == 0 {
            return None;
        }
        if reduced_motion {
            if let Some(timed) = self.timed.take() {
                self.offset_px = self.normalized_px(timed.to);
                self.velocity_px = 0.0;
                self.phase = CupertinoWheelMotionPhase::Idle;
                self.reset_snap_last_offset();
                return self.update_selected();
            }
            if self.snap.snapping_target().is_some() || self.velocity_px != 0.0 {
                // Reduced Motion lands straight on the settling item:
                // the running snap target, or the ballistic target of
                // the release velocity (clamped past-edge projections
                // included — the deferral dance is skipped entirely).
                let velocity = self.velocity_px;
                let target_px = self.snap.snapping_target().unwrap_or_else(|| {
                    self.snap.ballistic_target_offset(
                        self.offset_px,
                        self.max_offset_px(),
                        velocity,
                    )
                });
                self.offset_px = self.normalized_px(target_px);
                self.velocity_px = 0.0;
                self.phase = CupertinoWheelMotionPhase::Idle;
                self.reset_snap_last_offset();
                return self.update_selected();
            }
            return None;
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return None;
        }
        let dt = dt_secs.min(WHEEL_MAX_DT_SECS);
        if let Some(mut timed) = self.timed.take() {
            let previous = self.offset_px;
            let _ = timed.step(dt, false);
            self.offset_px = timed.value();
            if timed.is_complete() {
                self.offset_px = self.normalized_px(timed.to);
                self.velocity_px = 0.0;
                self.phase = CupertinoWheelMotionPhase::Idle;
                self.reset_snap_last_offset();
            } else {
                self.timed = Some(timed);
                if dt > 0.0 {
                    self.velocity_px = (self.offset_px - previous) / dt;
                }
            }
            return self.update_selected();
        }
        if self.velocity_px != 0.0 || self.snap.snapping_target().is_some() {
            let velocity = self.velocity_px;
            // Scenarios 1–2: the parent ballistics own this frame
            // (see `prime_settle`). Once the momentum exhausts, hand
            // the wheel to the snap settle in the same tick.
            if self
                .snap
                .defers_to_parent_ballistics(self.offset_px, self.max_offset_px(), velocity)
            {
                self.advance_parent_momentum(dt);
                if self.velocity_px == 0.0 {
                    self.offset_px = self.snap.step_with_velocity(
                        0.0,
                        self.offset_px,
                        self.max_offset_px(),
                        0.0,
                        false,
                    );
                    self.phase = if self.snap.snapping_target().is_some() {
                        CupertinoWheelMotionPhase::SpringSettle
                    } else {
                        CupertinoWheelMotionPhase::Idle
                    };
                } else {
                    self.phase = CupertinoWheelMotionPhase::Ballistic;
                }
                return self.update_selected();
            }
            self.offset_px = self.snap.step_with_velocity_and_tolerance(
                dt,
                self.offset_px,
                self.max_offset_px(),
                velocity,
                Tolerance::for_dpr(1.0),
                false,
            );
            if self.snap.snapping_target().is_none() {
                self.velocity_px = 0.0;
                self.phase = CupertinoWheelMotionPhase::Idle;
            } else {
                self.phase = CupertinoWheelMotionPhase::SpringSettle;
            }
            return self.update_selected();
        }
        None
    }

    /// Snaps the offset to the nearest item instantly and returns the new
    /// selected index when it changed (detached-headless helper).
    pub fn snap(&mut self) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        self.timed = None;
        self.phase = CupertinoWheelMotionPhase::Idle;
        self.velocity_px = 0.0;
        let items = (self.offset_px / self.item_extent).round();
        self.offset_px = self.normalized_px(items * self.item_extent);
        // (pivot-relative rounding: `items` counts from the pivot)
        self.refresh_snap();
        self.update_selected()
    }

    /// Jumps to `index` instantly and stops any motion (Flutter's
    /// `FixedExtentScrollController.jumpToItem`; detached-headless
    /// helper — spawned wheels use `FixedExtentSnap::jump_to_item`).
    pub fn jump_to(&mut self, index: usize) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        self.timed = None;
        self.phase = CupertinoWheelMotionPhase::Idle;
        self.offset_px = self.px_for_domain(self.clamp_index(index));
        self.velocity_px = 0.0;
        self.dragging = false;
        self.refresh_snap();
        self.update_selected()
    }

    /// Builds the semantic change event for `entity`.
    #[must_use]
    pub const fn changed_event(&self, entity: Entity) -> CupertinoPickerChanged {
        CupertinoPickerChanged {
            entity,
            index: self.selected_index,
        }
    }

    /// Clamps `index` into `0..item_count`.
    fn clamp_index(&self, index: usize) -> usize {
        if self.item_count == 0 {
            0
        } else {
            index.min(self.item_count - 1)
        }
    }

    /// Wraps (looping) or clamps (bounded) a pixel offset into the
    /// canonical lap (pivot-relative range); unbounded offsets
    /// pass through (the owner's settle clamp owns the domain).
    fn normalized_px(&self, value: f32) -> f32 {
        if self.item_count == 0 {
            return 0.0;
        }
        if !value.is_finite() {
            return self.offset_px;
        }
        if self.looping {
            let min_px = self.pixel_min_offset();
            (value - min_px).rem_euclid(usize_to_f32(self.item_count) * self.item_extent) + min_px
        } else if self.unbounded {
            value
        } else {
            value.clamp(self.pixel_min_offset(), self.max_offset_px())
        }
    }

    /// Keeps the snap mirror's movement detection aligned after a
    /// direct offset write (user drags cancel any running settle).
    const fn reset_snap_last_offset(&mut self) {
        self.refresh_snap();
    }

    /// Recomputes the selected index from the pixel offset.
    fn update_selected(&mut self) -> Option<usize> {
        if self.item_count == 0 {
            return None;
        }
        let logical = self.snap.logical_index_for_offset(self.offset_px);
        let index = self
            .snap
            .representative_index(logical)
            .and_then(|rep| usize::try_from(rep).ok())
            .unwrap_or_default();
        let index = if self.looping {
            index
        } else {
            index.min(self.item_count - 1)
        };
        if index == self.selected_index {
            None
        } else {
            self.selected_index = index;
            Some(index)
        }
    }
}

/// Normalizes a visible-slot request to an odd count in `1..=101`.
pub(super) fn normalize_visible_items(visible_items: u32) -> u32 {
    let clamped = visible_items.clamp(1, 101);
    if clamped.is_multiple_of(2) {
        clamped + 1
    } else {
        clamped
    }
}

#[cfg(test)]
mod tests {
    use super::CupertinoWheelState;

    #[test]
    fn wheel_offset_items_and_velocity_guard_invalid_item_extent() {
        let mut state = CupertinoWheelState {
            item_count: 5,
            item_extent: f32::NAN,
            velocity_px: 100.0,
            ..CupertinoWheelState::default()
        };
        assert_eq!(state.offset_items(), 0.0);
        assert_eq!(state.velocity(), 0.0);
        assert_eq!(state.relative_offset_items(), 0.0);

        state.item_extent = 0.0;
        assert_eq!(state.offset_items(), 0.0);
        assert_eq!(state.velocity(), 0.0);
        assert_eq!(state.relative_offset_items(), 0.0);

        state.item_extent = f32::INFINITY;
        assert_eq!(state.offset_items(), 0.0);
        assert_eq!(state.velocity(), 0.0);
    }
}

#[cfg(test)]
mod property_tests {
    use super::CupertinoWheelState;
    use crate::components::pickers::DEFAULT_ITEM_EXTENT;
    use bevy_ui_foundation::numeric::usize_to_f32;
    use proptest::prelude::*;

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::from_bits(0xffc0_0001)),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN_POSITIVE),
            Just(-f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(-f32::from_bits(1)),
            Just(f32::MIN),
            Just(f32::MAX),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    fn finite_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(f32::MIN_POSITIVE),
            Just(-f32::MIN_POSITIVE),
            Just(f32::from_bits(1)),
            Just(-f32::from_bits(1)),
            Just(f32::MIN),
            Just(f32::MAX),
            -1.0e12_f32..1.0e12_f32,
            -1.0_f32..1.0_f32,
        ]
    }

    fn invalid_item_extent() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::NAN),
            Just(f32::from_bits(0xffc0_0001)),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(0.0_f32),
            Just(-0.0_f32),
            Just(-f32::MIN_POSITIVE),
            Just(-f32::from_bits(1)),
            Just(f32::MIN),
            Just(-32.0_f32),
            -1.0e12_f32..-1.0e-12_f32,
        ]
    }

    fn valid_item_extent() -> impl Strategy<Value = f32> {
        prop_oneof![
            Just(f32::from_bits(1)),
            Just(f32::MIN_POSITIVE),
            Just(1.0_f32),
            Just(32.0_f32),
            Just(f32::MAX),
            1.0e-6_f32..1.0e6_f32,
        ]
    }

    fn bounded_count() -> impl Strategy<Value = usize> {
        prop_oneof![
            Just(0usize),
            Just(1usize),
            Just(2usize),
            Just(3usize),
            Just(7usize),
            Just(4096usize),
            0usize..4096,
        ]
    }

    fn nonzero_count() -> impl Strategy<Value = usize> {
        prop_oneof![
            Just(1usize),
            Just(2usize),
            Just(3usize),
            Just(7usize),
            Just(4096usize),
            Just(usize::MAX),
            1usize..4096,
        ]
    }

    const fn same_value(a: f32, b: f32) -> bool {
        a.to_bits() == b.to_bits()
            || (a.abs().to_bits() == 0.0_f32.to_bits() && b.abs().to_bits() == 0.0_f32.to_bits())
    }

    proptest! {
        #[test]
        fn new_sanitizes_invalid_item_extent(
            item_count in any::<usize>(),
            item_extent in invalid_item_extent(),
        ) {
            let state = CupertinoWheelState::new(item_count, item_extent);
            prop_assert_eq!(
                state.item_extent().to_bits(),
                DEFAULT_ITEM_EXTENT.to_bits()
            );
            prop_assert!(state.item_extent().is_finite());
            prop_assert!(state.item_extent() > 0.0);
        }

        #[test]
        fn new_preserves_valid_item_extent(
            item_count in any::<usize>(),
            item_extent in valid_item_extent(),
        ) {
            let state = CupertinoWheelState::new(item_count, item_extent);
            prop_assert_eq!(state.item_extent().to_bits(), item_extent.to_bits());
        }

        #[test]
        fn invalid_item_extent_makes_offset_helpers_inert(
            item_count in any::<usize>(),
            item_extent in invalid_item_extent(),
            offset_px in any_f32(),
            velocity_px in any_f32(),
            index_offset in any::<i64>(),
            looping in any::<bool>(),
            unbounded in any::<bool>(),
        ) {
            let mut state = CupertinoWheelState::new(item_count, 1.0);
            state.item_extent = item_extent;
            state.offset_px = offset_px;
            state.velocity_px = velocity_px;
            state.index_offset = index_offset;
            state.looping = looping;
            state.unbounded = unbounded;
            let offset_items = state.offset_items();
            let relative = state.relative_offset_items();
            let velocity = state.velocity();
            prop_assert_eq!(offset_items.to_bits(), 0.0_f32.to_bits());
            prop_assert_eq!(state.offset().to_bits(), 0.0_f32.to_bits());
            prop_assert_eq!(relative.to_bits(), 0.0_f32.to_bits());
            prop_assert_eq!(velocity.to_bits(), 0.0_f32.to_bits());
        }

        #[test]
        fn bounded_offset_helpers_are_finite_and_clamped(
            item_count in bounded_count(),
            item_extent in valid_item_extent(),
            offset_px in finite_f32(),
        ) {
            let mut state = CupertinoWheelState::new(item_count, item_extent);
            state.offset_px = offset_px;
            let offset = state.offset_items();
            let relative = state.relative_offset_items();
            prop_assert!(offset.is_finite());
            prop_assert!(relative.is_finite());
            prop_assert!(offset >= 0.0);
            prop_assert!(relative >= 0.0);
            prop_assert_eq!(state.offset().to_bits(), offset.to_bits());
            if item_count == 0 {
                prop_assert_eq!(offset.to_bits(), 0.0_f32.to_bits());
                prop_assert_eq!(relative.to_bits(), 0.0_f32.to_bits());
            } else {
                let max_index = usize_to_f32(item_count - 1);
                prop_assert!(
                    offset <= max_index,
                    "offset={offset} > max_index={max_index} for count={item_count}, extent={item_extent}, offset_px={offset_px}"
                );
                prop_assert!(
                    relative <= usize_to_f32(item_count),
                    "relative={relative} > count={item_count}, extent={item_extent}, offset_px={offset_px}"
                );
            }
        }

        #[test]
        fn bounded_offset_helpers_handle_usize_max_count(
            item_extent in valid_item_extent(),
            offset_px in finite_f32(),
        ) {
            let mut state = CupertinoWheelState::new(usize::MAX, item_extent);
            state.offset_px = offset_px;
            let offset = state.offset_items();
            let relative = state.relative_offset_items();
            prop_assert!(offset.is_finite());
            prop_assert!(relative.is_finite());
            prop_assert!(offset >= 0.0);
            prop_assert!(relative >= 0.0);
            prop_assert!(offset <= usize_to_f32(usize::MAX));
            prop_assert!(relative <= usize_to_f32(usize::MAX));
            prop_assert_eq!(state.offset().to_bits(), offset.to_bits());
        }

        #[test]
        fn looping_offset_helpers_wrap_into_range(
            item_count in nonzero_count(),
            item_extent in valid_item_extent(),
            offset_px in finite_f32(),
            index_offset in any::<i64>(),
        ) {
            prop_assume!((offset_px / item_extent).is_finite());
            let mut state = CupertinoWheelState::new(item_count, item_extent).with_looping(true);
            state.offset_px = offset_px;
            state.index_offset = index_offset;
            let offset = state.offset_items();
            let relative = state.relative_offset_items();
            prop_assert!(offset.is_finite());
            prop_assert!(relative.is_finite());
            prop_assert!(offset >= 0.0);
            prop_assert!(relative >= 0.0);
            prop_assert!(
                offset <= usize_to_f32(item_count),
                "offset={offset} > count={item_count} for extent={item_extent}, offset_px={offset_px}, index_offset={index_offset}"
            );
            prop_assert!(relative <= usize_to_f32(item_count));
            prop_assert_eq!(state.offset().to_bits(), offset.to_bits());
        }

        #[test]
        fn unbounded_offset_helpers_are_finite_and_expected(
            item_count in nonzero_count(),
            item_extent in valid_item_extent(),
            offset_px in finite_f32(),
            index_offset in any::<i64>(),
        ) {
            prop_assume!((offset_px / item_extent).is_finite());
            let mut state = CupertinoWheelState::new(item_count, item_extent).with_unbounded(true);
            state.offset_px = offset_px;
            state.index_offset = index_offset;
            let offset = state.offset_items();
            let relative = state.relative_offset_items();
            let expected_relative = offset_px / item_extent;
            prop_assert!(offset.is_finite());
            prop_assert!(relative.is_finite());
            prop_assert_eq!(relative.to_bits(), expected_relative.to_bits());
            if index_offset == 0 {
                prop_assert!(
                    same_value(offset, expected_relative),
                    "offset={offset}, expected={expected_relative} for offset_px={offset_px}, extent={item_extent}"
                );
            }
            prop_assert_eq!(state.offset().to_bits(), offset.to_bits());
        }

        #[test]
        fn velocity_divides_by_valid_item_extent(
            item_count in any::<usize>(),
            item_extent in valid_item_extent(),
            velocity_px in finite_f32(),
        ) {
            prop_assume!((velocity_px / item_extent).is_finite());
            let mut state = CupertinoWheelState::new(item_count, item_extent);
            state.velocity_px = velocity_px;
            let velocity = state.velocity();
            let expected = velocity_px / item_extent;
            prop_assert!(velocity.is_finite());
            prop_assert_eq!(velocity.to_bits(), expected.to_bits());
        }
    }
}

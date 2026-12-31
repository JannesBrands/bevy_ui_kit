//! Shared sheet state, swipe-to-dismiss, and drag bookkeeping.

#![allow(
    clippy::redundant_pub_crate,
    reason = "pub(crate) items are consumed across the private sheets_carousel/containment modules (fallback observer registration, drag axis/tracker queries)"
)]

use super::side_sheet::Md3ResolvedSide;
use crate::components::containment::WindowedVelocity;
use crate::core::events::DismissReason;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::math::Vec2;
use bevy::ui::UiTransform;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{AnimatedTransformState, EasingCurve, SpringScalar};

/// Drag distance after which a sheet is dismissed when its height is unknown.
pub const SHEET_DISMISS_DISTANCE_DP: f32 = 120.0;

/// Fraction of the sheet height that dismisses a swipe.
///
/// Flutter's `BottomSheet` closes once the drag passes
/// `_kCloseProgressThreshold = 0.5` of the sheet height
/// (`bottom_sheet.dart`), while the side-sheet gallery stage uses a fixed
/// 64 dp detent. The crate keeps a fraction-based threshold with a floor so a
/// short sheet stays draggable.
pub const SHEET_DISMISS_HEIGHT_FRACTION: f32 = 0.5;

/// Lower bound of the proportional dismiss threshold, in logical pixels.
///
/// Flutter's `BottomSheet` dismisses once the drag passes
/// `_kCloseProgressThreshold = 0.5` of the sheet height with no pixel
/// floor (`bottom_sheet.dart`), so the default is `0.0`. Hosts can still
/// opt into a floor through [`Md3SwipeToDismiss::min_distance`].
pub const SHEET_DISMISS_MIN_DISTANCE_DP: f32 = 0.0;

/// Drag velocity after which a sheet is dismissed.
///
/// WP-6 (N-32): unified with the fling threshold — Flutter's
/// `_kMinFlingVelocity = 700` (`bottom_sheet.dart:30`) is the single
/// velocity rule (outward fling at or past it dismisses, or steps to
/// the next detent when detent fractions are configured).
pub const SHEET_DISMISS_VELOCITY_DP_S: f32 = 700.0;

/// Inward drag distance that expands a collapsed side sheet or collapses an
/// expanded side sheet.
///
/// Side sheets are a crate extension and keep the detent stepping from the
/// legacy percentage model. Flutter's `BottomSheet` never changes detents on
/// release; its drag only moves toward dismissal and settles back open.
pub const SHEET_DETENT_DISTANCE_DP: f32 = 64.0;

/// Duration of the sheet enter transition in seconds.
///
/// Source: Flutter `_kBottomSheetEnterDuration = 250 ms`
/// (`bottom_sheet.dart:27`).
pub const SHEET_ENTER_SECS: f32 = 0.250;

/// Duration of the sheet exit transition in seconds.
///
/// Source: Flutter `_kBottomSheetExitDuration = 200 ms`
/// (`bottom_sheet.dart:28`).
pub const SHEET_EXIT_SECS: f32 = 0.200;

/// Optional enter/exit animation overrides for a sheet surface, mirroring
/// Flutter's `AnimationStyle` as used by `BottomSheet.animationStyle` and
/// `showModalBottomSheet(sheetAnimationStyle:)`.
///
/// Flutter references: `material/bottom_sheet.dart:676,890,1040-1049` and
/// `animation/animation_style.dart:19-45`. Every field is optional: an unset
/// duration falls back to [`SHEET_ENTER_SECS`] (forward / enter / drag-settle)
/// or [`SHEET_EXIT_SECS`] (reverse / dismiss), and an unset curve keeps the
/// legacy enter curve or its flipped exit counterpart.
///
/// Attach it through
/// [`Md3BottomSheet::animation_style`](super::Md3BottomSheet::animation_style)
/// (or [`Md3BottomSheet::no_animation`](super::Md3BottomSheet::no_animation));
/// the surface carries the component so the dismiss/open/drag handlers
/// resolve it per sheet.
///
/// The `duration_secs`/`curve` pair maps to Flutter's `AnimationStyle.duration`/
/// `curve` and drives the forward leg; `reverse_duration_secs`/`reverse_curve`
/// map to `reverseDuration`/`reverseCurve` and drive the reverse (dismiss) leg.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Md3SheetAnimationStyle {
    /// Forward (enter and drag-settle) duration in seconds; `None` keeps
    /// [`SHEET_ENTER_SECS`].
    pub duration_secs: Option<f32>,
    /// Reverse (dismiss/exit) duration in seconds; `None` keeps
    /// [`SHEET_EXIT_SECS`].
    pub reverse_duration_secs: Option<f32>,
    /// Forward curve; `None` keeps the `legacyDecelerate` enter curve.
    pub curve: Option<EasingCurve>,
    /// Reverse curve; `None` keeps the flipped legacy exit curve.
    pub reverse_curve: Option<EasingCurve>,
}

impl Md3SheetAnimationStyle {
    /// Creates a style with every field unset (the stock sheet animation).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            duration_secs: None,
            reverse_duration_secs: None,
            curve: None,
            reverse_curve: None,
        }
    }

    /// Flutter's `AnimationStyle.noAnimation`: both durations are zero, so
    /// enter, exit and drag-settle transitions resolve immediately.
    pub const NO_ANIMATION: Self = Self {
        duration_secs: Some(0.0),
        reverse_duration_secs: Some(0.0),
        curve: None,
        reverse_curve: None,
    };

    /// Returns [`Self::NO_ANIMATION`].
    #[must_use]
    pub const fn no_animation() -> Self {
        Self::NO_ANIMATION
    }

    /// Sets the forward (enter / settle) duration in seconds
    /// (`AnimationStyle.duration`).
    #[must_use]
    pub const fn duration_secs(mut self, seconds: f32) -> Self {
        self.duration_secs = Some(seconds);
        self
    }

    /// Sets the reverse (exit) duration in seconds
    /// (`AnimationStyle.reverseDuration`).
    #[must_use]
    pub const fn reverse_duration_secs(mut self, seconds: f32) -> Self {
        self.reverse_duration_secs = Some(seconds);
        self
    }

    /// Sets the forward curve (`AnimationStyle.curve`).
    #[must_use]
    pub const fn curve(mut self, curve: EasingCurve) -> Self {
        self.curve = Some(curve);
        self
    }

    /// Sets the reverse curve (`AnimationStyle.reverseCurve`).
    #[must_use]
    pub const fn reverse_curve(mut self, curve: EasingCurve) -> Self {
        self.reverse_curve = Some(curve);
        self
    }

    /// Resolved forward (enter / settle) duration in seconds.
    #[must_use]
    pub const fn resolved_enter_duration_secs(self) -> f32 {
        match self.duration_secs {
            Some(seconds) => positive_or(seconds, 0.0),
            None => SHEET_ENTER_SECS,
        }
    }

    /// Resolved reverse (exit) duration in seconds.
    #[must_use]
    pub const fn resolved_exit_duration_secs(self) -> f32 {
        match self.reverse_duration_secs {
            Some(seconds) => positive_or(seconds, 0.0),
            None => SHEET_EXIT_SECS,
        }
    }

    /// Resolved forward (enter / settle) curve.
    #[must_use]
    pub fn resolved_enter_curve(self) -> EasingCurve {
        self.curve.unwrap_or_else(sheet_enter_curve)
    }

    /// Resolved reverse (exit) curve.
    #[must_use]
    pub fn resolved_exit_curve(self) -> EasingCurve {
        self.reverse_curve.unwrap_or_else(sheet_exit_curve)
    }
}

/// Cubic-bezier control points of Flutter's `Easing.legacyDecelerate`
/// (`Cubic(0.0, 0.0, 0.2, 1.0)`), the modal sheet enter curve
/// (`bottom_sheet.dart:29`).
pub const SHEET_ENTER_CURVE_POINTS: [f32; 4] = [0.0, 0.0, 0.2, 1.0];

/// Cubic-bezier control points of the flipped enter curve used on exit:
/// `1 - legacyDecelerate(1 - t)`, i.e. `Cubic(0.8, 0.0, 1.0, 1.0)`.
///
/// Flutter's `CurvedAnimation` applies `reverseCurve` flipped while the controller
/// runs backwards (`bottom_sheet.dart:691-692`).
pub const SHEET_EXIT_CURVE_POINTS: [f32; 4] = [0.8, 0.0, 1.0, 1.0];

/// Fling velocity threshold in density-independent pixels per second.
///
/// Source: Flutter `_kMinFlingVelocity = 700.0` (`bottom_sheet.dart:30`): a
/// release faster than this flings the sheet to the next detent (or closed)
/// instead of settling by position.
pub const SHEET_FLING_VELOCITY_DP_S: f32 = 700.0;

/// How a sheet surface derives its extent (WP-6, N-29).
///
/// `Content` is the default for [`Md3BottomSheet`](super::Md3BottomSheet)
/// and mirrors Flutter's `BottomSheet`: the surface wraps its content,
/// with the modal route capping it at 9/16 of the parent unless
/// `isScrollControlled` (`scroll_controlled`) is true. `Fraction` is the
/// crate's explicit percentage-detent extension.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub enum Md3SheetSizing {
    /// Extent is a fraction of the viewport (bottom height / side width).
    Fraction(f32),
    /// Extent follows the content, with the modal 9/16 cap unless the
    /// sheet is scroll-controlled.
    #[default]
    Content,
}

impl Md3SheetSizing {
    /// Creates the fraction sizing mode.
    #[must_use]
    pub const fn fraction(fraction: f32) -> Self {
        Self::Fraction(fraction)
    }

    /// Returns `true` for [`Self::Content`].
    #[must_use]
    pub const fn is_content(self) -> bool {
        matches!(self, Self::Content)
    }

    /// Resolves the sheet extent fraction: the configured fraction, or the
    /// detent's fraction in content mode.
    #[must_use]
    pub const fn resolved_fraction(self, detent: Md3SheetDetent) -> f32 {
        match self {
            Self::Fraction(fraction) => fraction,
            Self::Content => detent.height_fraction(),
        }
    }
}

/// Configurable snap fractions of a sheet (WP-6, F-07).
///
/// Attached by the builders when `detent_fractions` is set; drag-end
/// settles snap to the nearest fraction (by position, or by fling
/// direction). Without this component the legacy detent-enum stepping
/// applies.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3SheetDetents {
    /// Sorted, clamped snap fractions in `0.0..=1.0`.
    pub fractions: Vec<f32>,
}

impl Md3SheetDetents {
    /// Sanitises raw fractions: non-finite values drop, the rest clamp
    /// to `0.0..=1.0`, sort, and deduplicate. `None` when nothing
    /// usable remains.
    #[must_use]
    pub fn sanitized(fractions: &[f32]) -> Option<Self> {
        let mut cleaned: Vec<f32> = fractions
            .iter()
            .filter(|fraction| fraction.is_finite())
            .map(|fraction| fraction.clamp(0.0, 1.0))
            .collect();
        cleaned.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        cleaned.dedup_by(|a, b| (*a - *b).abs() <= f32::EPSILON);
        (!cleaned.is_empty()).then_some(Self { fractions: cleaned })
    }
}

/// Enter curve for sheet slide/fade transitions.
pub(super) const fn sheet_enter_curve() -> EasingCurve {
    EasingCurve::Cubic(SHEET_ENTER_CURVE_POINTS)
}

/// Exit curve (flipped enter curve) for sheet slide/fade transitions.
pub(super) const fn sheet_exit_curve() -> EasingCurve {
    EasingCurve::Cubic(SHEET_EXIT_CURVE_POINTS)
}

/// Barrier entry curve: Flutter's `PopupRoute.barrierCurve` defaults to
/// `Curves.ease` (`routes.dart:1869`), applied to the raw route
/// animation, so the barrier alpha follows `ease(t)` over the enter
/// duration (`bottom_sheet.dart:1184`).
pub(super) const fn sheet_barrier_enter_curve() -> EasingCurve {
    EasingCurve::Ease
}

/// Barrier exit curve: on the reverse leg the barrier alpha is still
/// `ease(controllerValue)` with the controller running 1 -> 0, i.e.
/// `ease(1 - x)` over the exit duration — the flipped `ease` cubic
/// (control points point-flipped from `(0.25, 0.1, 0.25, 1.0)`).
pub(super) const fn sheet_barrier_exit_curve() -> EasingCurve {
    EasingCurve::Cubic([0.75, 0.0, 0.75, 0.9])
}

/// Outward unit offset of a sheet: down for a bottom sheet, towards the
/// docked edge for a side sheet. `1.0` is fully hidden (the surface is
/// translated by its own extent, mirroring Flutter's
/// `Offset(0, size.height - childHeight * animationValue)`,
/// `bottom_sheet.dart:625`).
pub(super) const fn sheet_outward_offset(axis: Md3SheetDragAxis) -> Vec2 {
    if axis.horizontal {
        Vec2::new(axis.outward_sign, 0.0)
    } else {
        Vec2::new(0.0, 1.0)
    }
}

/// Builds the settled fractional-translation state for a sheet surface.
///
/// Visible sheets start docked (offset zero); hidden sheets start fully out
/// towards their edge. The primitives step writes the eased offset into
/// [`UiTransform`] every frame while a timed curve is in flight.
pub(super) fn md3_sheet_transform(
    axis: Md3SheetDragAxis,
    visible: bool,
) -> (AnimatedTransformState, UiTransform) {
    let offset = if visible {
        Vec2::ZERO
    } else {
        sheet_outward_offset(axis)
    };
    (
        AnimatedTransformState {
            offset_x: Some(SpringScalar::new(offset.x)),
            offset_y: Some(SpringScalar::new(offset.y)),
            ..AnimatedTransformState::default()
        },
        bevy_ui_foundation::numeric::percent_translation(offset.x, offset.y),
    )
}

/// Which edge a sheet is docked to.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SheetKind {
    /// Sheet docked to the bottom edge.
    #[default]
    Bottom,
    /// Sheet docked to the leading or trailing edge.
    Side,
}

impl Md3SheetKind {
    /// Every sheet kind in stable order.
    pub const ALL: [Self; 2] = [Self::Bottom, Self::Side];

    /// Returns `true` for [`Self::Bottom`].
    #[must_use]
    pub const fn is_bottom(self) -> bool {
        matches!(self, Self::Bottom)
    }
}

/// Whether a sheet blocks the application behind it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SheetMode {
    /// Non-modal sheet that coexists with the main content.
    #[default]
    Standard,
    /// Modal sheet above a blocking scrim.
    Modal,
}

impl Md3SheetMode {
    /// Every sheet mode in stable order.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Modal];

    /// Returns `true` for [`Self::Modal`].
    #[must_use]
    pub const fn is_modal(self) -> bool {
        matches!(self, Self::Modal)
    }
}

/// Extent detent of a sheet.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3SheetDetent {
    /// Sheet is fully hidden.
    Hidden,
    /// Sheet covers half of the viewport.
    #[default]
    Collapsed,
    /// Sheet covers the full viewport height (fraction sizing; modal sheets
    /// still apply the 9/16 route cap unless `scroll_controlled` is set).
    Expanded,
}

impl Md3SheetDetent {
    /// Every detent in ascending height order.
    pub const ALL: [Self; 3] = [Self::Hidden, Self::Collapsed, Self::Expanded];

    /// Resolves the sheet height as a fraction of the viewport.
    #[must_use]
    pub const fn height_fraction(self) -> f32 {
        match self {
            Self::Hidden => 0.0,
            Self::Collapsed => 0.5,
            Self::Expanded => 1.0,
        }
    }

    /// Returns `true` for [`Self::Hidden`].
    #[must_use]
    pub const fn is_hidden(self) -> bool {
        matches!(self, Self::Hidden)
    }
}

/// Runtime state attached to a spawned bottom or side sheet.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SheetState {
    /// Sheet kind.
    pub kind: Md3SheetKind,
    /// Standard or modal presentation.
    pub mode: Md3SheetMode,
    /// Current vertical detent.
    pub detent: Md3SheetDetent,
    /// Current extent fraction of the viewport (WP-6, F-07).
    ///
    /// Mirrors [`Self::detent`] for the legacy enum detents
    /// (0.0/0.5/1.0) and carries the exact configured snap fraction
    /// when [`Md3SheetDetents`] are attached. With the default
    /// content sizing the fraction is metadata for the logical detent and
    /// does not drive the surface height.
    pub fraction: f32,
    /// Current drag offset in density-independent pixels.
    pub drag_offset: f32,
    /// Measured sheet height in density-independent pixels.
    ///
    /// `0.0` means the height has not been resolved yet; the swipe threshold
    /// then falls back to [`SHEET_DISMISS_DISTANCE_DP`]. Real layouts fill the
    /// value from `ComputedNode` so dismissal uses the proportional
    /// `50 %`-of-height rule (M1.3).
    pub sheet_height_dp: f32,
    /// Measured sheet width in density-independent pixels.
    ///
    /// Side sheets dismiss by width, not height: the proportional threshold
    /// resolves against this value (Flutter's drawer/side-sheet extent), and
    /// the settle animation converts a live pixel drag into a fraction of
    /// it. `0.0` means unmeasured; the spawn path seeds it from the
    /// configured side-sheet width and real layouts refresh it from
    /// `ComputedNode`.
    pub sheet_width_dp: f32,
    /// Whether user gestures may dismiss the sheet.
    pub dismissible: bool,
}

impl crate::components::containment::surfaces::Md3ModalState for Md3SheetState {
    fn modal_is_present(&self) -> bool {
        !self.detent.is_hidden()
    }

    fn modal_can_dismiss(&self, _reason: DismissReason) -> bool {
        self.dismissible
    }
}

impl Md3SheetState {
    /// Creates a collapsed, dismissible sheet state.
    #[must_use]
    pub const fn new(kind: Md3SheetKind, mode: Md3SheetMode) -> Self {
        Self {
            kind,
            mode,
            detent: Md3SheetDetent::Collapsed,
            fraction: Md3SheetDetent::Collapsed.height_fraction(),
            drag_offset: 0.0,
            sheet_height_dp: 0.0,
            sheet_width_dp: 0.0,
            dismissible: true,
        }
    }

    /// Records the measured sheet height used by the proportional threshold.
    pub const fn set_sheet_height(&mut self, height_dp: f32) {
        if height_dp > 0.0 {
            self.sheet_height_dp = height_dp;
        }
    }

    /// Records the measured sheet width used by the side-sheet proportional
    /// threshold and settle conversion.
    pub const fn set_sheet_width(&mut self, width_dp: f32) {
        if width_dp > 0.0 {
            self.sheet_width_dp = width_dp;
        }
    }

    /// Extent the proportional dismiss threshold and settle fractions
    /// resolve against: height for bottom sheets, width for side sheets.
    #[must_use]
    pub const fn dismiss_extent_dp(self) -> f32 {
        if self.kind.is_bottom() {
            self.sheet_height_dp
        } else {
            self.sheet_width_dp
        }
    }

    /// Returns `true` when the sheet is visible.
    #[must_use]
    pub const fn is_open(self) -> bool {
        !self.detent.is_hidden()
    }

    /// Effective extent fraction: the maintained [`Self::fraction`]
    /// when positive, falling back to the detent enum's fraction for
    /// hosts that write `detent` directly.
    #[must_use]
    pub const fn extent_fraction(self) -> f32 {
        if self.fraction > 0.0 {
            self.fraction
        } else {
            self.detent.height_fraction()
        }
    }

    /// Moves to `detent`, keeping [`Self::fraction`] in step.
    pub const fn set_detent(&mut self, detent: Md3SheetDetent) {
        self.detent = detent;
        self.fraction = detent.height_fraction();
    }

    /// Adds a signed drag delta in density-independent pixels.
    ///
    /// The offset tracks the live translation of the surface: outward travel
    /// (positive) accumulates, inward travel (negative) reduces it again, and
    /// the result never goes below the docked edge. This mirrors Flutter's
    /// `BottomSheet`, which clamps the animation value to `0..=1` while the
    /// pointer moves in both directions (`bottom_sheet.dart`).
    pub const fn apply_drag(&mut self, delta_dp: f32) {
        let next = self.drag_offset + delta_dp;
        self.drag_offset = if next > 0.0 { next } else { 0.0 };
    }

    /// Settles a finished drag gesture and returns the dismissal reason.
    ///
    /// A cancelled or non-dismissible gesture resets the drag offset and
    /// returns `None`. A completed swipe moves the sheet to
    /// [`Md3SheetDetent::Hidden`].
    #[must_use]
    pub const fn settle(
        &mut self,
        gesture: &Md3SwipeToDismiss,
        velocity_dp_s: f32,
    ) -> Option<DismissReason> {
        if self.dismissible && gesture.should_dismiss(self.drag_offset, velocity_dp_s) {
            self.set_detent(Md3SheetDetent::Hidden);
            self.drag_offset = 0.0;
            Some(DismissReason::Swipe)
        } else {
            self.drag_offset = 0.0;
            None
        }
    }

    /// Settles a finished pointer gesture including the collapse/expand path.
    ///
    /// `directional_delta_dp` is signed along the outward axis: positive means
    /// the sheet was pulled toward its docked edge (down for a bottom sheet,
    /// toward the nearest side for a side sheet). Outward travel past the
    /// dismiss threshold hides the sheet. Bottom sheets otherwise settle back
    /// open like Flutter's `BottomSheet`; side sheets keep the crate's
    /// detent stepping (inward travel past [`SHEET_DETENT_DISTANCE_DP`] moves
    /// the sheet to [`Md3SheetDetent::Expanded`], outward travel from
    /// [`Md3SheetDetent::Expanded`] collapses it).
    ///
    /// [`Self::settle`] stays the pure dismissal primitive so existing hosts
    /// keep the old contract; pointer input uses this richer variant.
    #[must_use]
    pub fn settle_with_detents(
        &mut self,
        gesture: &Md3SwipeToDismiss,
        velocity_dp_s: f32,
        directional_delta_dp: f32,
    ) -> Option<DismissReason> {
        if self.dismissible
            && gesture.should_dismiss_for_extent(
                self.drag_offset,
                velocity_dp_s,
                self.dismiss_extent_dp(),
            )
        {
            self.set_detent(Md3SheetDetent::Hidden);
            self.drag_offset = 0.0;
            return Some(DismissReason::Swipe);
        }
        self.drag_offset = 0.0;
        // Flutter's BottomSheet never changes detents on release; the side
        // sheet is a crate extension and keeps its detent stepping.
        if !self.kind.is_bottom() {
            match self.detent {
                _ if directional_delta_dp <= -SHEET_DETENT_DISTANCE_DP => {
                    self.set_detent(Md3SheetDetent::Expanded);
                }
                Md3SheetDetent::Expanded if directional_delta_dp >= SHEET_DETENT_DISTANCE_DP => {
                    self.set_detent(Md3SheetDetent::Collapsed);
                }
                _ => {}
            }
        }
        None
    }

    /// Moves the sheet to [`Md3SheetDetent::Expanded`].
    pub const fn expand(&mut self) {
        self.set_detent(Md3SheetDetent::Expanded);
        self.drag_offset = 0.0;
    }

    /// Moves the sheet to [`Md3SheetDetent::Collapsed`].
    pub const fn collapse(&mut self) {
        self.set_detent(Md3SheetDetent::Collapsed);
        self.drag_offset = 0.0;
    }
}

impl Default for Md3SheetState {
    fn default() -> Self {
        Self::new(Md3SheetKind::Bottom, Md3SheetMode::Standard)
    }
}

/// Detent a sheet rested at while open, restored by [`open_sheet`].
///
/// A dismissed sheet keeps this value so reopening returns to the height it
/// had before the dismissal instead of always snapping to the builder default.
/// Flutter's `BottomSheet`/`Drawer` reopen at their previous extent because the
/// animation controller value is simply driven back to one.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3SheetRestingDetent(pub(super) Md3SheetDetent);

/// Exact fraction a sheet rested at before dismissal (WP-6, F-07),
/// restored by `open_sheet` alongside [`Md3SheetRestingDetent`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3SheetRestingFraction(pub(super) f32);

impl Md3SheetRestingFraction {
    /// Creates the marker at `fraction`.
    pub(super) const fn new(fraction: f32) -> Self {
        Self(fraction)
    }
}

/// Open resting detent for a sheet kind that has no previous detent yet.
pub(super) const fn default_open_detent(kind: Md3SheetKind) -> Md3SheetDetent {
    if kind.is_bottom() {
        Md3SheetDetent::Collapsed
    } else {
        Md3SheetDetent::Expanded
    }
}

/// Swipe-to-dismiss threshold configuration.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SwipeToDismiss {
    /// Whether swipe dismissal is enabled.
    pub enabled: bool,
    /// Fallback distance threshold used when the sheet height is unknown.
    pub distance_threshold_dp: f32,
    /// Fraction of the measured sheet height that dismisses the swipe.
    pub distance_fraction: f32,
    /// Lower bound of the proportional distance threshold.
    pub min_distance_dp: f32,
    /// Velocity threshold in density-independent pixels per second.
    pub velocity_threshold_dp_s: f32,
}

impl Md3SwipeToDismiss {
    /// Creates the default swipe configuration.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            enabled: true,
            distance_threshold_dp: SHEET_DISMISS_DISTANCE_DP,
            distance_fraction: SHEET_DISMISS_HEIGHT_FRACTION,
            min_distance_dp: SHEET_DISMISS_MIN_DISTANCE_DP,
            velocity_threshold_dp_s: SHEET_DISMISS_VELOCITY_DP_S,
        }
    }

    /// Enables or disables swipe dismissal.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Sets the fallback distance threshold in density-independent pixels.
    #[must_use]
    pub const fn distance_threshold(mut self, distance_dp: f32) -> Self {
        self.distance_threshold_dp = distance_dp;
        self
    }

    /// Sets the fraction of the measured sheet height that dismisses a swipe.
    #[must_use]
    pub const fn distance_fraction(mut self, fraction: f32) -> Self {
        self.distance_fraction = fraction;
        self
    }

    /// Sets the lower bound of the proportional distance threshold.
    #[must_use]
    pub const fn min_distance(mut self, distance_dp: f32) -> Self {
        self.min_distance_dp = distance_dp;
        self
    }

    /// Sets the velocity threshold in density-independent pixels per second.
    #[must_use]
    pub const fn velocity_threshold(mut self, velocity_dp_s: f32) -> Self {
        self.velocity_threshold_dp_s = velocity_dp_s;
        self
    }

    /// Resolves the dismiss distance for a sheet of `sheet_height_dp`.
    ///
    /// A sheet that has not been measured yet falls back to
    /// [`Self::distance_threshold_dp`]; measured sheets use
    /// `max(min_distance_dp, distance_fraction * height)`, matching Flutter's
    /// `_kCloseProgressThreshold = 0.5`. The default `min_distance_dp` is
    /// zero (Flutter parity); hosts can opt into a floor explicitly.
    #[must_use]
    pub const fn resolved_distance_threshold(&self, sheet_height_dp: f32) -> f32 {
        if sheet_height_dp > 0.0 {
            let proportional = self.distance_fraction * sheet_height_dp;
            if proportional > self.min_distance_dp {
                proportional
            } else {
                self.min_distance_dp
            }
        } else {
            self.distance_threshold_dp
        }
    }

    /// Returns `true` when the drag should dismiss the sheet.
    #[must_use]
    pub const fn should_dismiss(&self, drag_offset_dp: f32, velocity_dp_s: f32) -> bool {
        self.enabled
            && (drag_offset_dp >= self.distance_threshold_dp
                || velocity_dp_s >= self.velocity_threshold_dp_s)
    }

    /// Returns `true` when the drag should dismiss a sheet of `sheet_height_dp`.
    ///
    /// Unlike [`Self::should_dismiss`], a measured height switches the distance
    /// test to the proportional M3 rule while the velocity threshold stays
    /// absolute.
    #[must_use]
    pub const fn should_dismiss_for_height(
        &self,
        drag_offset_dp: f32,
        velocity_dp_s: f32,
        sheet_height_dp: f32,
    ) -> bool {
        self.enabled
            && (drag_offset_dp >= self.resolved_distance_threshold(sheet_height_dp)
                || velocity_dp_s >= self.velocity_threshold_dp_s)
    }

    /// Returns `true` when the drag should dismiss a sheet whose dismiss
    /// extent (height for bottom sheets, width for side sheets) is
    /// `extent_dp`. Side sheets must resolve against width: a 304 dp side
    /// sheet thresholds at 152 dp, not at its (viewport-height) height.
    #[must_use]
    pub const fn should_dismiss_for_extent(
        &self,
        drag_offset_dp: f32,
        velocity_dp_s: f32,
        extent_dp: f32,
    ) -> bool {
        self.enabled
            && (drag_offset_dp >= self.resolved_distance_threshold(extent_dp)
                || velocity_dp_s >= self.velocity_threshold_dp_s)
    }
}

impl Default for Md3SwipeToDismiss {
    fn default() -> Self {
        Self::new()
    }
}

/// Marker for the drag handle of a bottom sheet.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SheetDragHandle;

/// Route anchor carried by a sheet surface
/// (`showModalBottomSheet(anchorPoint:)`, `bottom_sheet.dart:1305`).
///
/// Flutter wraps the modal route in a `DisplayFeatureSubScreen`
/// around this point (`bottom_sheet.dart:1131`); the sheet's route
/// wrapper owns the sub-screen placement and reduced child media query
/// (ADAPT-29), while this marker stays on the surface as the public
/// anchor datum for hosts.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SheetAnchorPoint {
    /// Anchor point in viewport coordinates (dp).
    pub point: Vec2,
}

/// Link from a sheet's handle button wrapper to its sheet (WP-6, N-30).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3SheetHandleButton {
    /// Sheet entity dismissed on activation.
    pub(crate) sheet: Entity,
}

/// Axis along which a sheet accepts a dismiss/expand drag.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3SheetDragAxis {
    /// `true` for side sheets (horizontal), `false` for bottom sheets.
    pub(super) horizontal: bool,
    /// Sign that converts a pointer delta into outward (dismiss) travel.
    pub(super) outward_sign: f32,
}

impl Md3SheetDragAxis {
    /// Drag axis for a bottom sheet: vertical, with downward travel outward.
    pub(super) const fn bottom() -> Self {
        Self {
            horizontal: false,
            outward_sign: 1.0,
        }
    }

    /// Drag axis for a side sheet docked at `side`: horizontal, with travel
    /// away from the docked edge treated as outward.
    pub(super) const fn side(side: Md3ResolvedSide) -> Self {
        Self {
            horizontal: true,
            // A left sheet is dismissed by dragging left (negative x), a right
            // sheet by dragging right (positive x).
            outward_sign: if side.is_left() { -1.0 } else { 1.0 },
        }
    }

    /// Projects a pointer delta onto the outward axis.
    pub(super) fn project(self, delta: Vec2) -> f32 {
        if self.horizontal {
            delta.x * self.outward_sign
        } else {
            delta.y * self.outward_sign
        }
    }
}

/// Touch slop in dp a sheet drag must travel before it is accepted
/// (`kTouchSlop`, `gesture_settings.dart`): Flutter's vertical drag
/// recognizer debits the travel up to acceptance, so only movement after
/// the accepting segment translates the sheet.
pub(crate) const SHEET_DRAG_SLOP_DP: f32 = 18.0;

/// Live bookkeeping for an in-flight sheet drag.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub(crate) struct Md3SheetDragTracker {
    /// Signed outward travel accumulated since the drag started, before
    /// the slop debit (see [`SHEET_DRAG_SLOP_DP`]).
    pub(super) raw_offset_dp: f32,
    /// Raw travel at the segment that accepted the drag; `None` until
    /// the accumulated travel first exceeds the slop. Movement before
    /// acceptance never translates the sheet, mirroring Flutter's
    /// `VerticalDragGestureRecognizer` (`onlyAcceptDragOnThreshold`).
    pub(super) accepted_base_dp: Option<f32>,
    /// Inward travel accumulated during the gesture (negative outward delta).
    pub(super) inward_dp: f32,
    /// Outward velocity in dp/s, estimated over the last few drag events
    /// (`sum(delta) / sum(dt)`) so a single coarse event does not fling the
    /// sheet on its own. Flutter estimates the release velocity from the
    /// recent drag history the same way (`VelocityTracker`).
    pub(super) velocity: WindowedVelocity,
    /// Signed live translation applied to the surface node, outward positive.
    pub(super) live_offset_dp: f32,
    /// Whether a drag gesture currently owns this sheet.
    ///
    /// Set at drag start and cleared by the first drag-end handler that
    /// settles the gesture. The clear makes settlement idempotent: the
    /// stock `Button` observer consumes `PointerDragEnd` on sheet content
    /// buttons, so the containment-wide fallback observer (see
    /// `on_sheet_pointer_drag_end_fallback`) and the sheet's own observer
    /// can both observe the same release, but only the first settles it.
    pub(super) active: bool,
}

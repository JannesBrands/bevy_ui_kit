//! Scaffold FAB placement helpers added by WP-10 (M13, re-audit SC1):
//! the docked/contained vertical offsets and the
//! `FloatingActionButtonAnimator` pass.
//!
//! Flutter's `FloatingActionButtonLocation`s compose a horizontal
//! placement (`FabStartOffsetX`/`FabCenterOffsetX`/`FabEndOffsetX`,
//! `floating_action_button_location.dart:664-696`) with a vertical one.
//!
//! The vertical formulas are `FabTopOffsetY` `:540-552`,
//! `FabFloatOffsetY` `:555-582`, `FabDockedOffsetY` `:585-630`, and
//! `FabContainedOffsetY` `:633-662`.
//!
//! The float formula's inset rides
//! [`super::scaffold::Md3ScaffoldGeometry`]; the top formula
//! (`fab_top_offset_dp`) and the slot measurement helpers moved here with
//! the placement enums for the LOC limit.
//!
//! This module carries the docked/contained counterparts in the scaffold
//! sync's bottom-inset space (distance from the scaffold bottom to the
//! FAB's bottom edge), the animator enum, and the runtime state machine the
//! scaffold sync drives when `Md3ScaffoldState::fab_location` changes.
//!
//! The animator mirrors Flutter's default *scaling* animator
//! (`floating_action_button_location.dart:957-1007`,
//! `scaffold.dart:2790-2794`): the move controller runs for
//! `kFloatingActionButtonSegue * 2` (400 ms).
//!
//! During the first half the FAB stays at the begin offset while its scale
//! eases 1 → 0, at the midpoint the offset jumps to the end location, and
//! during the second half the scale eases 0 → 1 (`Curves.ease`
//! intervals).
//!
//! The pieces run on the foundation [`AnimatedTransformState`] timed
//! curves, so `UiMotionConfig` reduced-motion snapping applies without a
//! second motion path.
//!
//! Two deliberate simplifications against Flutter (WP-10 is
//! `UMSETZEN-VEREINFACHT`):
//!
//! * the scaling animator's entrance rotation (a quarter-turn
//!   `TrainHopping` rotation tween) is not modelled,
//! * an interrupted transition restarts from the current visual offset
//!   with a fresh segue pair instead of Flutter's `getAnimationRestart`
//!   progress remap (`scaffold.dart:2726-2728`).
//!
//! `mini*` locations are likewise not modelled here: a mini FAB is the
//! [`crate::components::actions::Md3FabSize::Small`] anatomy (40 dp), and
//! its 4 dp `kMiniButtonOffsetAdjustment` edge nudge
//! (`floating_action_button_location.dart:38-60`) has no location variant
//! to attach to in this simplified scope.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::ui::{ComputedNode, Node, UiTransform, Val};
use bevy_ui_foundation::motion::{AnimatedTransformState, EasingCurve, SpringScalar};
use bevy_ui_foundation::numeric::{percent_translation, positive_or};

use super::scaffold::{SCAFFOLD_FAB_MARGIN_DP, SCAFFOLD_FAB_STANDARD_DIAMETER_DP, sanitise_extent};
use crate::foundations::theme::LayoutDirection;

/// Duration of one FAB segue leg in seconds.
///
/// Flutter's `kFloatingActionButtonToggle` segue is
/// `kFloatingActionButtonSegue = Duration(milliseconds: 200)`
/// (`floating_action_button_location.dart:31`); the scaling animator
/// spends one segue scaling out and one scaling back in
/// (`scaffold.dart:2793` runs the move controller for `segue * 2`).
pub const SCAFFOLD_FAB_SEGUE_SECS: f32 = 0.2;

/// Total duration of a scaling FAB location transition in seconds:
/// Flutter's move controller duration `kFloatingActionButtonSegue * 2`
/// (`scaffold.dart:2793`), i.e. 400 ms.
pub const SCAFFOLD_FAB_MOVE_SECS: f32 = SCAFFOLD_FAB_SEGUE_SECS * 2.0;

/// How a scaffold's FAB moves between locations at runtime.
///
/// Mirrors the two built-in Flutter animators
/// (`floating_action_button_location.dart:874,951`): [`Self::Scaling`]
/// is the default (`Scaffold.floatingActionButtonAnimator` falls back
/// to `_kDefaultFloatingActionButtonAnimator == scaling`,
/// `scaffold.dart:2787-2788`); [`Self::NoAnimation`] snaps to the new
/// location (`getOffset` returns `end` at every progress,
/// `:1013-1015`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabAnimator {
    /// Scale out at the old location, jump, scale back in (Flutter's
    /// default `FloatingActionButtonAnimator.scaling`).
    #[default]
    Scaling,
    /// Jump straight to the new location (Flutter's
    /// `FloatingActionButtonAnimator.noAnimation`).
    NoAnimation,
}

impl Md3FabAnimator {
    /// Every animator in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Scaling, Self::NoAnimation];

    /// Returns `true` for the scaling animator.
    #[must_use]
    pub const fn is_scaling(self) -> bool {
        matches!(self, Self::Scaling)
    }
}

/// Static floating-action-button placement inside a [`super::scaffold::Md3Scaffold`].
///
/// Mirrors Flutter's `FloatingActionButtonLocation`s
/// (`floating_action_button_location.dart`):
///
/// * the `Float` variants sit above the bottom widgets (`FabFloatOffsetY`,
///   `:555-582`),
/// * the `Top` variants straddle the app-bar/body boundary (`FabTopOffsetY`,
///   `:540-552`),
/// * the `Docked` variants (WP-10) centre the FAB on the top of the bottom
///   widgets (`FabDockedOffsetY`, `:585-630`),
/// * `EndContained` centres it inside the bottom-widgets band
///   (`FabContainedOffsetY`, `:633-662`).
///
/// `Start`/`End` resolve directionally (`_leftOffsetX`/`_rightOffsetX`,
/// `:517-528`).
///
/// The `mini*` location variants are intentionally not modelled (WP-10
/// simplified scope): a mini FAB is the
/// [`crate::components::actions::Md3FabSize::Small`] anatomy, and its 4 dp
/// edge nudge (`kMiniButtonOffsetAdjustment`, `:38-60`) has no location
/// variant to attach to.
///
/// Runtime changes of the location animate through [`Md3FabAnimator`] (see
/// [`super::scaffold_fab`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabLocation {
    /// Bottom-end above the bottom widgets (Flutter's default location).
    #[default]
    EndFloat,
    /// Bottom-center above the bottom widgets.
    CenterFloat,
    /// Bottom-start above the bottom widgets.
    StartFloat,
    /// Straddling the app-bar bottom edge at the end side.
    EndTop,
    /// Straddling the app-bar bottom edge in the center.
    CenterTop,
    /// Straddling the app-bar bottom edge at the start side.
    StartTop,
    /// Centred on the top of the bottom widgets at the start side.
    StartDocked,
    /// Centred on the top of the bottom widgets in the center.
    CenterDocked,
    /// Centred on the top of the bottom widgets at the end side.
    EndDocked,
    /// Centred inside the bottom-widgets band at the end side.
    EndContained,
}

/// Vertical placement family of an [`Md3FabLocation`].
///
/// Mirrors Flutter's vertical offset mixins: `FabTopOffsetY`
/// (`floating_action_button_location.dart:540-552`), `FabFloatOffsetY`
/// (`:555-582`), `FabDockedOffsetY` (`:585-630`), and
/// `FabContainedOffsetY` (`:633-662`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabVerticalPlacement {
    /// Straddling the app-bar/body boundary (`FabTopOffsetY`).
    Top,
    /// Floating above the bottom widgets (`FabFloatOffsetY`).
    Float,
    /// Centred on the top of the bottom widgets (`FabDockedOffsetY`).
    Docked,
    /// Centred inside the bottom-widgets band (`FabContainedOffsetY`).
    Contained,
}

impl Md3FabLocation {
    /// Every FAB location in stable declaration order.
    pub const ALL: [Self; 10] = [
        Self::EndFloat,
        Self::CenterFloat,
        Self::StartFloat,
        Self::EndTop,
        Self::CenterTop,
        Self::StartTop,
        Self::StartDocked,
        Self::CenterDocked,
        Self::EndDocked,
        Self::EndContained,
    ];

    /// Returns `true` for the app-bar-straddling top locations.
    #[must_use]
    pub const fn is_top(self) -> bool {
        matches!(self, Self::EndTop | Self::CenterTop | Self::StartTop)
    }

    /// Returns `true` for the locations centred on the top of the
    /// bottom widgets (`FabDockedOffsetY`).
    #[must_use]
    pub const fn is_docked(self) -> bool {
        matches!(
            self,
            Self::StartDocked | Self::CenterDocked | Self::EndDocked
        )
    }

    /// Returns `true` for the location centred inside the
    /// bottom-widgets band (`FabContainedOffsetY`).
    #[must_use]
    pub const fn is_contained(self) -> bool {
        matches!(self, Self::EndContained)
    }

    /// Returns the vertical placement family of this location.
    #[must_use]
    pub const fn vertical_placement(self) -> Md3FabVerticalPlacement {
        match self {
            Self::EndTop | Self::CenterTop | Self::StartTop => Md3FabVerticalPlacement::Top,
            Self::EndFloat | Self::CenterFloat | Self::StartFloat => Md3FabVerticalPlacement::Float,
            Self::StartDocked | Self::CenterDocked | Self::EndDocked => {
                Md3FabVerticalPlacement::Docked
            }
            Self::EndContained => Md3FabVerticalPlacement::Contained,
        }
    }

    /// Resolves the directional start/end side into a physical edge.
    ///
    /// Flutter resolves `start`/`end` FAB locations through the ambient
    /// text direction (`floating_action_button_location.dart:517-528`):
    /// under RTL the start side is the physical right edge.
    #[must_use]
    pub const fn physical_horizontal(self, direction: LayoutDirection) -> Md3FabPhysicalHorizontal {
        match self {
            Self::CenterFloat | Self::CenterTop | Self::CenterDocked => {
                Md3FabPhysicalHorizontal::Center
            }
            Self::StartFloat | Self::StartTop | Self::StartDocked => {
                if direction.is_rtl() {
                    Md3FabPhysicalHorizontal::Right
                } else {
                    Md3FabPhysicalHorizontal::Left
                }
            }
            Self::EndFloat | Self::EndTop | Self::EndDocked | Self::EndContained => {
                if direction.is_rtl() {
                    Md3FabPhysicalHorizontal::Left
                } else {
                    Md3FabPhysicalHorizontal::Right
                }
            }
        }
    }
}

/// Physical horizontal placement of an FAB after directional resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3FabPhysicalHorizontal {
    /// Physical left edge.
    Left,
    /// Horizontally centered.
    Center,
    /// Physical right edge.
    Right,
}

/// Bottom inset of a docked FAB wrapper in `dp`.
///
/// `FabDockedOffsetY` (`floating_action_button_location.dart:590-629`)
/// centres the FAB on the `contentBottom` line (the top of the bottom
/// widgets) unless a cramped bottom margin pushes it clear of the keyboard
/// or the safe area.
///
/// `contentMargin` is the distance from the scaffold bottom to that line,
/// here `content_bottom_inset_dp`; `bottomMinInset` is the minimum bottom
/// inset:
///
/// * `contentMargin > bottomMinInset + fabHeight / 2` ⇒ margin `0`;
/// * no keyboard (`bottomMinInset == 0`) ⇒ the bottom view padding;
/// * otherwise half the FAB height plus the 16 dp FAB margin, so the FAB
///   centre sits that far above the keyboard.
///
/// Expressed as a distance from the scaffold bottom to the FAB's bottom
/// edge, the centre-on-the-line case is
/// `content_bottom_inset_dp - fab_height_dp / 2 + safe_margin_dp`.
///
/// That is lifted over a bottom sheet (`contentBottom - sheet - fabHeight /
/// 2` in Flutter's top-origin space) and clamped so the FAB never leaves
/// the scaffold (`maxFabY`, `:627-628`).
///
/// The snack-bar term of the Flutter formula is carried as a parameter; the
/// scaffold sync passes `0.0` because it does not measure the snack-bar
/// height (the same simplification the float inset already makes).
///
/// A non-positive `fab_height_dp` falls back to the standard 56 dp
/// diameter, matching the resolver's pre-measurement fallback.
#[must_use]
pub fn fab_docked_bottom_inset_dp(
    content_bottom_inset_dp: f32,
    min_inset_bottom_dp: f32,
    min_view_padding_bottom_dp: f32,
    bottom_sheet_height_dp: f32,
    snack_bar_height_dp: f32,
    fab_height_dp: f32,
) -> f32 {
    let content_margin_dp = sanitise_extent(content_bottom_inset_dp);
    let bottom_min_inset_dp = sanitise_extent(min_inset_bottom_dp);
    let bottom_view_padding_dp = sanitise_extent(min_view_padding_bottom_dp);
    let bottom_sheet_height_dp = sanitise_extent(bottom_sheet_height_dp);
    let snack_bar_height_dp = sanitise_extent(snack_bar_height_dp);
    let fab_height_dp = fab_height_or_standard(fab_height_dp);
    let safe_margin_dp = if content_margin_dp > bottom_min_inset_dp + fab_height_dp / 2.0 {
        0.0
    } else if bottom_min_inset_dp == 0.0 {
        bottom_view_padding_dp
    } else {
        fab_height_dp / 2.0 + SCAFFOLD_FAB_MARGIN_DP
    };
    let mut bottom_inset_dp = content_margin_dp - fab_height_dp / 2.0 + safe_margin_dp;
    if snack_bar_height_dp > 0.0 {
        bottom_inset_dp =
            bottom_inset_dp.max(content_margin_dp + snack_bar_height_dp + SCAFFOLD_FAB_MARGIN_DP);
    }
    if bottom_sheet_height_dp > 0.0 {
        bottom_inset_dp =
            bottom_inset_dp.max(content_margin_dp + bottom_sheet_height_dp - fab_height_dp / 2.0);
    }
    bottom_inset_dp.max(safe_margin_dp)
}

/// Bottom inset of a contained FAB wrapper in `dp`.
///
/// `FabContainedOffsetY` (`floating_action_button_location.dart:638-661`)
/// centres the FAB inside the bottom-widgets band: when the band is taller
/// than the bottom view padding plus the FAB, no safe margin is added,
/// otherwise the bottom view padding is.
///
/// Converted to a bottom inset the centred candidate is
/// `(contentMargin + bottomViewPadding - fabHeight) / 2`, clamped by the
/// `maxFabY` screen-edge rule (`:658-660`).
///
/// A non-positive `fab_height_dp` falls back to the standard 56 dp
/// diameter.
#[must_use]
pub fn fab_contained_bottom_inset_dp(
    content_bottom_inset_dp: f32,
    min_view_padding_bottom_dp: f32,
    fab_height_dp: f32,
) -> f32 {
    let content_margin_dp = sanitise_extent(content_bottom_inset_dp);
    let bottom_view_padding_dp = sanitise_extent(min_view_padding_bottom_dp);
    let fab_height_dp = fab_height_or_standard(fab_height_dp);
    let safe_margin_dp = if content_margin_dp > bottom_view_padding_dp + fab_height_dp {
        0.0
    } else {
        bottom_view_padding_dp
    };
    ((content_margin_dp + bottom_view_padding_dp - fab_height_dp) / 2.0).max(safe_margin_dp)
}

/// Falls back to the standard FAB diameter for a missing measurement.
const fn fab_height_or_standard(fab_height_dp: f32) -> f32 {
    positive_or(fab_height_dp, SCAFFOLD_FAB_STANDARD_DIAMETER_DP)
}

/// Measures a node subtree's width in `dp` (the horizontal sibling of
/// the scaffold sync's height measurement): the computed size wins,
/// else the requested `width`/`min_width`, else the widest direct
/// child, depth-capped like the height walk.
pub(super) fn measured_width(
    entity: Entity,
    nodes: &mut Query<&mut Node>,
    computed: &Query<&ComputedNode>,
    children: &Query<&Children>,
    depth: u32,
) -> f32 {
    if let Ok(computed) = computed.get(entity) {
        let measured = sanitise_extent(computed.size().x * computed.inverse_scale_factor());
        if measured > 0.0 {
            return measured;
        }
    }
    if depth >= 4 {
        return 0.0;
    }
    let own = nodes.get_mut(entity).map_or(0.0, |node| {
        px_or_zero(node.width).max(px_or_zero(node.min_width))
    });
    if own > 0.0 {
        return own;
    }
    children.get(entity).map_or(0.0, |kids| {
        kids.iter()
            .map(|child| measured_width(*child, nodes, computed, children, depth + 1))
            .fold(0.0_f32, f32::max)
    })
}

/// Extracts a pixel length from a [`Val`], else `0.0`.
const fn px_or_zero(value: Val) -> f32 {
    match value {
        Val::Px(px) => sanitise_extent(px),
        _ => 0.0,
    }
}

/// Top-left corner of a FAB wrapper in scaffold coordinates, resolved
/// from its absolute `Node` insets.
///
/// The scaffold sync positions the wrapper with `left`/`right`/`top`/
/// `bottom` insets (both horizontal insets set for the centered
/// locations), so the begin/end offsets Flutter's animator consumes
/// (`scaffold.dart:1176-1186`) are recovered here.
///
/// A single set inset pins that edge, two set insets centre between them,
/// and no set inset centres against the scaffold extent.
#[must_use]
pub fn fab_top_left_dp(
    left: Val,
    right: Val,
    top: Val,
    bottom: Val,
    scaffold_size_dp: Vec2,
    fab_size_dp: Vec2,
) -> Vec2 {
    let scaffold_size_dp = Vec2::new(
        sanitise_extent(scaffold_size_dp.x),
        sanitise_extent(scaffold_size_dp.y),
    );
    let fab_size_dp = Vec2::new(
        fab_height_or_standard(fab_size_dp.x),
        fab_height_or_standard(fab_size_dp.y),
    );
    Vec2::new(
        axis_top_left(left, right, scaffold_size_dp.x, fab_size_dp.x),
        axis_top_left(top, bottom, scaffold_size_dp.y, fab_size_dp.y),
    )
}

/// One axis of [`fab_top_left_dp`].
fn axis_top_left(start: Val, end: Val, extent_dp: f32, size_dp: f32) -> f32 {
    match (px_value(start), px_value(end)) {
        (Some(start_px), Some(end_px)) => {
            start_px + ((extent_dp - start_px - end_px - size_dp) / 2.0).max(0.0)
        }
        (Some(start_px), None) => start_px,
        (None, Some(end_px)) => extent_dp - end_px - size_dp,
        (None, None) => ((extent_dp - size_dp) / 2.0).max(0.0),
    }
}

/// Extracts a finite pixel payload from a [`Val`].
const fn px_value(value: Val) -> Option<f32> {
    match value {
        Val::Px(px) if px.is_finite() => Some(px),
        _ => None,
    }
}

/// The wrapper's current `UiTransform` translation in `dp`.
///
/// Percentage translations (the form [`AnimatedTransformState`]
/// writes) resolve against the FAB size; pixel translations pass
/// through and any other unit counts as zero.
#[must_use]
pub fn translation_dp(transform: &UiTransform, fab_size_dp: Vec2) -> Vec2 {
    Vec2::new(
        translation_component(transform.translation.x, fab_size_dp.x),
        translation_component(transform.translation.y, fab_size_dp.y),
    )
}

/// One component of [`translation_dp`].
fn translation_component(value: Val, fab_size_dp: f32) -> f32 {
    match value {
        Val::Px(px) if px.is_finite() => px,
        Val::Percent(pct) if pct.is_finite() && fab_size_dp.is_finite() => {
            pct / 100.0 * fab_size_dp
        }
        _ => 0.0,
    }
}

/// Phase of a scaling FAB location transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Md3FabAnimationPhase {
    /// No transition running; the wrapper sits at its location.
    Settled,
    /// Scaling 1 → 0 while held at the begin offset (first segue).
    ScalingOut,
    /// Offset jumped to the end location; scaling 0 → 1 (second segue).
    ScalingIn,
}

/// Runtime location-tracking state for one scaffold's FAB animator.
///
/// Installed on the scaffold root at spawn next to
/// [`super::scaffold::Md3ScaffoldState`]; the scaffold geometry sync
/// compares `Md3ScaffoldState::fab_location` against the tracked
/// target location each frame and drives the transition on
/// the FAB wrapper's [`AnimatedTransformState`]. Hosts retarget the
/// FAB by writing `Md3ScaffoldState::fab_location` — the next sync
/// frame starts (or restarts) the animator.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3FabAnimatorState {
    /// Location the wrapper is settled at or animating towards.
    pub(super) target_location: Md3FabLocation,
    /// Current transition phase.
    pub(super) phase: Md3FabAnimationPhase,
}

impl Md3FabAnimatorState {
    /// Creates a settled animator state for `location`.
    #[must_use]
    pub(super) const fn new(location: Md3FabLocation) -> Self {
        Self {
            target_location: location,
            phase: Md3FabAnimationPhase::Settled,
        }
    }

    /// Drives one frame of the location transition.
    ///
    /// `frame` carries the wrapper's transform state plus the begin
    /// (previous target), end (current target), and current visual
    /// top-left positions in scaffold coordinates; the visual position
    /// (end plus the in-flight `UiTransform` translation) is what an
    /// interrupted transition restarts from.
    pub(super) fn drive(&mut self, frame: FabAnimatorFrame<'_>) {
        let FabAnimatorFrame {
            transform_state,
            transform,
            location,
            animator,
            previous_position_dp,
            visual_position_dp,
            target_position_dp,
            fab_size_dp,
        } = frame;
        if !animator.is_scaling() {
            if self.target_location != location || self.phase != Md3FabAnimationPhase::Settled {
                self.target_location = location;
                self.phase = Md3FabAnimationPhase::Settled;
                reset_fab_transform(transform_state, transform);
            }
            return;
        }
        match self.phase {
            Md3FabAnimationPhase::Settled => {
                if self.target_location != location {
                    self.target_location = location;
                    // Settled restarts begin at the previous target
                    // position (Flutter resolves the begin offset from
                    // the previous location, `scaffold.dart:1179-1181`),
                    // resolved from the wrapper insets before this
                    // frame's write.
                    self.begin_scaling_out(
                        transform_state,
                        transform,
                        previous_position_dp,
                        target_position_dp,
                        fab_size_dp,
                    );
                }
            }
            Md3FabAnimationPhase::ScalingOut => {
                if self.target_location != location {
                    self.target_location = location;
                    self.begin_scaling_out(
                        transform_state,
                        transform,
                        visual_position_dp,
                        target_position_dp,
                        fab_size_dp,
                    );
                } else if timed_scale_completed(transform_state) {
                    // Midpoint: Flutter's scaling `getOffset` jumps to
                    // `end` at progress 0.5 (`:961-967`); the offset
                    // resets to identity while the scale halts at 0
                    // and the second segue grows it back.
                    set_offset_fraction(transform_state, Vec2::ZERO);
                    transform_state.set_timed_scale(
                        1.0,
                        SCAFFOLD_FAB_SEGUE_SECS,
                        EasingCurve::Ease,
                    );
                    self.phase = Md3FabAnimationPhase::ScalingIn;
                    write_fab_transform(transform_state, transform);
                }
            }
            Md3FabAnimationPhase::ScalingIn => {
                if self.target_location != location {
                    self.target_location = location;
                    self.begin_scaling_out(
                        transform_state,
                        transform,
                        visual_position_dp,
                        target_position_dp,
                        fab_size_dp,
                    );
                } else if timed_scale_completed(transform_state) {
                    self.phase = Md3FabAnimationPhase::Settled;
                }
            }
        }
    }

    /// Starts (or restarts) the scale-out leg from the visual position.
    fn begin_scaling_out(
        &mut self,
        transform_state: &mut AnimatedTransformState,
        transform: &mut UiTransform,
        visual_position_dp: Vec2,
        target_position_dp: Vec2,
        fab_size_dp: Vec2,
    ) {
        set_offset_fraction(
            transform_state,
            offset_fraction(visual_position_dp, target_position_dp, fab_size_dp),
        );
        transform_state.set_timed_scale(0.0, SCAFFOLD_FAB_SEGUE_SECS, EasingCurve::Ease);
        self.phase = Md3FabAnimationPhase::ScalingOut;
        write_fab_transform(transform_state, transform);
    }
}

/// One frame of animator inputs for [`Md3FabAnimatorState::drive`].
pub(super) struct FabAnimatorFrame<'a> {
    /// The FAB wrapper's animated transform state.
    pub(super) transform_state: &'a mut AnimatedTransformState,
    /// The FAB wrapper's rendered transform.
    pub(super) transform: &'a mut UiTransform,
    /// Location currently requested by `Md3ScaffoldState::fab_location`.
    pub(super) location: Md3FabLocation,
    /// Animator chosen for the scaffold.
    pub(super) animator: Md3FabAnimator,
    /// Previous target top-left (the wrapper insets before this
    /// frame's write), in scaffold coordinates.
    pub(super) previous_position_dp: Vec2,
    /// Visual top-left before this frame's drive (target plus the
    /// in-flight translation), in scaffold coordinates.
    pub(super) visual_position_dp: Vec2,
    /// Top-left of the location the wrapper's `Node` insets now
    /// resolve to.
    pub(super) target_position_dp: Vec2,
    /// Measured FAB size (standard-diameter fallback applied by the
    /// caller), used to express the offset as a fraction of the node.
    pub(super) fab_size_dp: Vec2,
}

/// Builds the settled transform pair a FAB wrapper spawns with.
///
/// Identity scale/offset springs, so timed scale retargets seed from
/// `1.0` and the foundation step writes a true identity until the
/// first location change.
#[must_use]
pub fn fab_transform_seed() -> (AnimatedTransformState, UiTransform) {
    let state = AnimatedTransformState {
        scale_x: Some(SpringScalar::new(1.0)),
        scale_y: Some(SpringScalar::new(1.0)),
        offset_x: Some(SpringScalar::new(0.0)),
        offset_y: Some(SpringScalar::new(0.0)),
        ..AnimatedTransformState::default()
    };
    (state, UiTransform::default())
}

/// Converts a pixel delta into a fraction of the FAB size, the unit
/// [`AnimatedTransformState`] offsets use (percent of the node).
fn offset_fraction(visual_dp: Vec2, target_dp: Vec2, fab_size_dp: Vec2) -> Vec2 {
    let delta = visual_dp - target_dp;
    Vec2::new(
        fraction_component(delta.x, fab_size_dp.x),
        fraction_component(delta.y, fab_size_dp.y),
    )
}

/// One component of [`offset_fraction`].
fn fraction_component(delta_dp: f32, size_dp: f32) -> f32 {
    if size_dp.is_finite() && size_dp > 0.0 && delta_dp.is_finite() {
        delta_dp / size_dp
    } else {
        0.0
    }
}

/// Pins the offset springs at `fraction` (no timed curve): the
/// wrapper holds this translation while the scale leg runs.
fn set_offset_fraction(state: &mut AnimatedTransformState, fraction: Vec2) {
    state.offset_x = Some(SpringScalar::new(fraction.x));
    state.offset_y = Some(SpringScalar::new(fraction.y));
    state.offset_x_timed = None;
    state.offset_y_timed = None;
}

/// Returns `true` once both seeded scale curves have completed.
fn timed_scale_completed(state: &AnimatedTransformState) -> bool {
    let x_done = state
        .scale_x_timed
        .as_ref()
        .is_none_or(|curve| curve.completed);
    let y_done = state
        .scale_y_timed
        .as_ref()
        .is_none_or(|curve| curve.completed);
    x_done && y_done
}

/// Resets the wrapper transform to identity (no-animation jumps and
/// settled restarts): springs pinned, timed curves dropped.
fn reset_fab_transform(state: &mut AnimatedTransformState, transform: &mut UiTransform) {
    state.scale_x = Some(SpringScalar::new(1.0));
    state.scale_y = Some(SpringScalar::new(1.0));
    set_offset_fraction(state, Vec2::ZERO);
    state.scale_x_timed = None;
    state.scale_y_timed = None;
    state.timed_pending = false;
    write_fab_transform(state, transform);
}

/// Writes the state's current scale/offset into the rendered
/// transform immediately, mirroring the foundation step's guarded
/// writes, so a location change is visually continuous within the
/// frame that seeds it regardless of system order.
fn write_fab_transform(state: &AnimatedTransformState, transform: &mut UiTransform) {
    if let Some(offset) = state.offset_value() {
        transform.translation = percent_translation(offset.x, offset.y).translation;
    }
    if let Some(scale) = state.scale_value() {
        transform.scale = scale;
    }
}

/// Top offset of a top-location FAB wrapper in `dp`.
///
/// Flutter straddles the FAB over the app-bar/body boundary:
/// `contentTop - fabHeight / 2` while the app bar is taller than the top
/// safe inset, else the top safe inset itself (`FabTopOffsetY`,
/// `floating_action_button_location.dart:544-551`, with Flutter's
/// `contentTop` for FAB purposes always being the app-bar height,
/// `scaffold.dart:1165-1167`).
pub(super) const fn fab_top_offset_dp(
    app_bar_height_dp: f32,
    fab_height_dp: f32,
    safe_top_dp: f32,
) -> f32 {
    if app_bar_height_dp > safe_top_dp {
        let straddle = app_bar_height_dp - fab_height_dp / 2.0;
        if straddle > safe_top_dp {
            straddle
        } else {
            safe_top_dp
        }
    } else {
        safe_top_dp
    }
}

/// Extracts a positive pixel length from a [`Val`], else `0.0`.
const fn px_or(value: Val) -> f32 {
    match value {
        Val::Px(px) => sanitise_extent(px),
        _ => 0.0,
    }
}

/// Resolves the scaffold root size in `dp` for FAB animator offsets:
/// the computed size when layout ran, else the viewport extent (the
/// headless fallback the rest of the sync already degrades to).
pub(super) fn computed_scaffold_size(
    root_entity: Entity,
    computed: &Query<&ComputedNode>,
    viewport_size_dp: Vec2,
) -> Vec2 {
    if let Ok(computed) = computed.get(root_entity) {
        let size = computed.size() * computed.inverse_scale_factor();
        let size = Vec2::new(sanitise_extent(size.x), sanitise_extent(size.y));
        if size.x > 0.0 && size.y > 0.0 {
            return size;
        }
    }
    Vec2::new(
        sanitise_extent(viewport_size_dp.x),
        sanitise_extent(viewport_size_dp.y),
    )
}

/// Measures a slot's height in `dp`.
///
/// With a layout engine the [`ComputedNode`] size wins (converted through
/// its inverse scale factor, like the snackbar clip measurement).
///
/// Headless apps without `UiPlugin` have no computed sizes, so the
/// requested `height`/`min_height` of the slot is the fallback; for
/// auto-height slots it is the sum of its direct children's requested
/// heights. This keeps the geometry honest in both worlds.
pub(super) fn measured_height(
    entity: Entity,
    nodes: &mut Query<&mut Node>,
    computed: &Query<&ComputedNode>,
    children: &Query<&Children>,
    depth: u32,
) -> f32 {
    if let Ok(computed) = computed.get(entity) {
        let measured = sanitise_extent(computed.size().y * computed.inverse_scale_factor());
        if measured > 0.0 {
            return measured;
        }
        // A zero computed size is ambiguous: headless hosts without the
        // layout plugin carry a default (zero) `ComputedNode`, so fall
        // through to the requested-height measurement below. A genuinely
        // empty slot still measures zero there.
    }
    if depth >= 4 {
        return 0.0;
    }
    let own = nodes
        .get_mut(entity)
        .map_or(0.0, |node| px_or(node.height).max(px_or(node.min_height)));
    if own > 0.0 {
        return own;
    }
    children.get(entity).map_or(0.0, |kids| {
        kids.iter()
            .map(|child| measured_height(*child, nodes, computed, children, depth + 1))
            .sum()
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Md3FabAnimationPhase, Md3FabAnimator, Md3FabAnimatorState, fab_contained_bottom_inset_dp,
        fab_docked_bottom_inset_dp, fab_top_left_dp, fab_transform_seed,
    };
    use crate::components::navigation::scaffold::Md3FabLocation;
    use bevy::math::Vec2;
    use bevy::ui::{UiTransform, Val};

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn docked_centres_the_fab_on_the_bottom_bar_top() {
        // `FabDockedOffsetY`: content margin 80 dp above the bottom
        // min-inset 0 + fab/2 28 ⇒ safe margin 0, centre on the 80 dp
        // line ⇒ bottom inset 80 - 28 = 52 dp.
        assert_close(
            fab_docked_bottom_inset_dp(80.0, 0.0, 0.0, 0.0, 0.0, 56.0),
            52.0,
        );
        // No bottom bar, no keyboard: the safe margin is the bottom
        // view padding (24 dp) and the FAB resolves to sitting on it.
        assert_close(
            fab_docked_bottom_inset_dp(0.0, 0.0, 24.0, 0.0, 0.0, 56.0),
            24.0,
        );
        // Keyboard up (min inset 300 replaces the content bottom):
        // safe margin = fab/2 + 16 = 44, bottom = 300 - 28 + 44.
        assert_close(
            fab_docked_bottom_inset_dp(300.0, 300.0, 0.0, 0.0, 0.0, 56.0),
            316.0,
        );
        // A 48 dp sheet straddles under the FAB centre: the bottom
        // inset rises to 80 + 48 - 28 = 100 dp.
        assert_close(
            fab_docked_bottom_inset_dp(80.0, 0.0, 0.0, 48.0, 0.0, 56.0),
            100.0,
        );
    }

    #[test]
    fn contained_centres_the_fab_inside_the_bottom_bar_band() {
        // `FabContainedOffsetY`: 80 dp band, 56 dp FAB, no view
        // padding ⇒ (80 - 56) / 2 = 12 dp of air on each side.
        assert_close(fab_contained_bottom_inset_dp(80.0, 0.0, 56.0), 12.0);
        // 24 dp view padding with an 80 dp band: the band is not
        // taller than padding + FAB, so the safe margin (24 dp) wins
        // and the centred candidate is (80 + 24 - 56) / 2 = 24 dp.
        assert_close(fab_contained_bottom_inset_dp(80.0, 24.0, 56.0), 24.0);
        // Empty band: clamped to the screen bottom minus the padding.
        assert_close(fab_contained_bottom_inset_dp(0.0, 24.0, 56.0), 24.0);
    }

    #[test]
    fn top_left_resolves_insets_to_scaffold_coordinates() {
        let scaffold = Vec2::new(400.0, 800.0);
        let fab = Vec2::new(56.0, 56.0);
        // End-float insets: right 16, bottom 96.
        let pos = fab_top_left_dp(
            Val::Auto,
            Val::Px(16.0),
            Val::Auto,
            Val::Px(96.0),
            scaffold,
            fab,
        );
        assert_close(pos.x, 400.0 - 16.0 - 56.0);
        assert_close(pos.y, 800.0 - 96.0 - 56.0);
        // Centered insets (both 0) centre the wrapper.
        let pos = fab_top_left_dp(
            Val::Px(0.0),
            Val::Px(0.0),
            Val::Auto,
            Val::Px(52.0),
            scaffold,
            fab,
        );
        assert_close(pos.x, (400.0 - 56.0) / 2.0);
        assert_close(pos.y, 800.0 - 52.0 - 56.0);
        // Top location: top inset pins the top edge.
        let pos = fab_top_left_dp(
            Val::Px(16.0),
            Val::Auto,
            Val::Px(36.0),
            Val::Auto,
            scaffold,
            fab,
        );
        assert_close(pos.x, 16.0);
        assert_close(pos.y, 36.0);
    }

    fn complete_scale_curves(state: &mut bevy_ui_foundation::motion::AnimatedTransformState) {
        for slot in [&mut state.scale_x_timed, &mut state.scale_y_timed] {
            if let Some(curve) = slot.as_mut() {
                complete_curve(curve);
            }
        }
        state.timed_pending = false;
    }

    fn complete_curve(curve: &mut bevy_ui_foundation::motion::TimedCurve) {
        curve.elapsed_secs = curve.duration_secs;
        curve.completed = true;
    }

    #[test]
    fn scaling_animator_holds_offset_then_jumps_at_the_midpoint() {
        // EndFloat (328, 648) → CenterFloat (172, 648) on a 400x800
        // scaffold with a 56 dp FAB and a 96 dp float bottom inset.
        let (mut state, mut transform) = fab_transform_seed();
        let mut animator = Md3FabAnimatorState::new(Md3FabLocation::EndFloat);
        let fab = Vec2::splat(56.0);
        let target = Vec2::new(172.0, 648.0);
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::CenterFloat,
            animator: Md3FabAnimator::Scaling,
            previous_position_dp: Vec2::new(328.0, 648.0),
            visual_position_dp: Vec2::new(328.0, 648.0),
            target_position_dp: target,
            fab_size_dp: fab,
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::ScalingOut);
        // The wrapper holds the begin offset as a fraction of itself:
        // (328 - 172) / 56 = 2.7857, rendered immediately.
        let offset = state.offset_value().unwrap_or(Vec2::NAN);
        assert_close(offset.x, 156.0 / 56.0);
        assert_close(offset.y, 0.0);
        assert_close(state.scale_x_timed.map_or(f32::NAN, |curve| curve.to), 0.0);
        let UiTransform { translation, .. } = transform;
        assert_eq!(translation.x, Val::Percent(156.0 / 56.0 * 100.0));

        // First segue completes: offset jumps to the end location and
        // the scale grows back towards 1.
        complete_scale_curves(&mut state);
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::CenterFloat,
            animator: Md3FabAnimator::Scaling,
            previous_position_dp: target,
            visual_position_dp: target,
            target_position_dp: target,
            fab_size_dp: fab,
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::ScalingIn);
        let offset = state.offset_value().unwrap_or(Vec2::NAN);
        assert_close(offset.x, 0.0);
        assert_close(state.scale_x_timed.map_or(f32::NAN, |curve| curve.to), 1.0);

        // Second segue completes: settled at the new location.
        complete_scale_curves(&mut state);
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::CenterFloat,
            animator: Md3FabAnimator::Scaling,
            previous_position_dp: target,
            visual_position_dp: target,
            target_position_dp: target,
            fab_size_dp: fab,
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::Settled);
        assert_eq!(animator.target_location, Md3FabLocation::CenterFloat);
    }

    #[test]
    fn no_animation_animator_jumps_straight_to_identity() {
        let (mut state, mut transform) = fab_transform_seed();
        transform.translation = bevy::ui::Val2::new(Val::Percent(50.0), Val::Px(0.0));
        let mut animator = Md3FabAnimatorState::new(Md3FabLocation::EndFloat);
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::EndDocked,
            animator: Md3FabAnimator::NoAnimation,
            previous_position_dp: Vec2::new(328.0, 648.0),
            visual_position_dp: Vec2::new(328.0, 648.0),
            target_position_dp: Vec2::new(328.0, 692.0),
            fab_size_dp: Vec2::splat(56.0),
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::Settled);
        assert_eq!(animator.target_location, Md3FabLocation::EndDocked);
        let offset = state.offset_value().unwrap_or(Vec2::NAN);
        assert_close(offset.x, 0.0);
        assert_close(offset.y, 0.0);
    }

    #[test]
    fn interrupted_transition_restarts_from_the_visual_position() {
        let (mut state, mut transform) = fab_transform_seed();
        let mut animator = Md3FabAnimatorState::new(Md3FabLocation::EndFloat);
        let fab = Vec2::splat(56.0);
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::CenterFloat,
            animator: Md3FabAnimator::Scaling,
            previous_position_dp: Vec2::new(328.0, 648.0),
            visual_position_dp: Vec2::new(328.0, 648.0),
            target_position_dp: Vec2::new(172.0, 648.0),
            fab_size_dp: fab,
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::ScalingOut);
        // Mid-flight the host retargets to EndTop (328, 36): the
        // offset re-derives from the still-visual position.
        animator.drive(super::FabAnimatorFrame {
            transform_state: &mut state,
            transform: &mut transform,
            location: Md3FabLocation::EndTop,
            animator: Md3FabAnimator::Scaling,
            previous_position_dp: Vec2::new(328.0, 648.0),
            visual_position_dp: Vec2::new(328.0, 648.0),
            target_position_dp: Vec2::new(328.0, 36.0),
            fab_size_dp: fab,
        });
        assert_eq!(animator.phase, Md3FabAnimationPhase::ScalingOut);
        assert_eq!(animator.target_location, Md3FabLocation::EndTop);
        let offset = state.offset_value().unwrap_or(Vec2::NAN);
        assert_close(offset.x, 0.0);
        assert_close(offset.y, (648.0 - 36.0) / 56.0);
    }
}

//! Selection, drawer, surface, and tab-indicator animation state machines.

use super::model::{
    Md3NavigationDrawerRevealMode, Md3TabIndicatorAnimation, Md3TabsVariant,
    NAVIGATION_DRAWER_WIDTH_DP,
};
use crate::components::containment::WindowedVelocity;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::motion::{DurationToken, EasingToken};
use crate::foundations::theme::ThemeTextColorAnimated;
use crate::usize_to_f32;
use bevy::color::{Color, Mix};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::{Commands, Query};
use bevy::math::{Rot2, Vec2};
use bevy::text::TextColor;
use bevy::ui::{UiTransform, Val, Val2};
use bevy_ui_foundation::numeric::{fraction_or, move_towards, positive_or};
use bevy_ui_foundation::{DragStartBehavior, EasingCurve, TickerGate};

// Flutter `Curves.ease` / `Curves.easeInOut` are sampled through the
// canonical foundation `EasingCurve` (`Ease` / `EaseInOut`) below; the
// control-point literals live only in foundation and in
// `crate::foundations::motion::EASE`.

/// Duration of the navigation-bar per-destination selection controller
/// (`NavigationBar.animationDuration` default, `navigation_bar.dart:308`).
pub(super) const NAVIGATION_BAR_SELECTION_DURATION_SECS: f32 = 0.5;

/// Duration of the navigation-rail per-destination controllers
/// (`kThemeAnimationDuration`, `navigation_rail.dart:434`).
pub(super) const NAVIGATION_RAIL_DESTINATION_DURATION_SECS: f32 = 0.2;

/// Duration of the navigation indicator fade (`navigation_bar.dart:869`).
pub(super) const NAVIGATION_INDICATOR_FADE_DURATION_SECS: f32 = 0.1;

/// Minimum fling velocity of a drawer drag in dp/s (Flutter
/// `_kMinFlingVelocity = 365` dp/s, `material/drawer.dart`); the progress
/// threshold divides it by the configured drawer width.
pub(super) const DRAWER_MIN_FLING_DP_PER_SEC: f32 = 365.0;

/// Sanitises a drawer width in dp: finite positive values win, anything
/// else falls back to Flutter's 304 dp (`Drawer._kWidth`,
/// `material/drawer.dart:61`).
pub(super) const fn sanitize_drawer_width_dp(width_dp: f32) -> f32 {
    positive_or(width_dp, NAVIGATION_DRAWER_WIDTH_DP)
}

/// Samples Flutter's `Curves.ease` (`Cubic(0.25, 0.1, 0.25, 1.0)`) via the
/// canonical foundation curve (`EasingCurve::Ease`, points
/// `crate::foundations::motion::EASE`).
pub(super) fn curves_ease(t: f32) -> f32 {
    EasingCurve::Ease.ease(t)
}

/// Samples Flutter's `Curves.easeInOut` (`Cubic(0.42, 0.0, 0.58, 1.0)`) via
/// the canonical foundation curve.
pub(super) fn curves_ease_in_out(t: f32) -> f32 {
    EasingCurve::EaseInOut.ease(t)
}

/// Samples `Curves.easeInOutCubicEmphasized` via the Material emphasized token.
pub(super) fn curves_ease_in_out_cubic_emphasized(t: f32) -> f32 {
    EasingToken::EmphasizedCubic.sample(t)
}

/// In-flight width transition of an expanding or collapsing navigation rail.
///
/// Flutter's `NavigationRail` lerps the extended width over
/// `kThemeAnimationDuration = 200 ms` with `Curves.easeInOut`
/// (`navigation_rail.dart:618-635`).
///
/// The crate keeps the interpolation on the surface root so the collapsed and
/// expanded item layouts can follow the same progress value.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3NavigationSurfaceTransition {
    /// Current eased progress, `0.0` collapsed and `1.0` expanded.
    pub(super) progress: f32,
    /// Progress the transition is heading towards.
    pub(super) target: f32,
    /// Duration of one width transition in seconds.
    pub(super) duration: f32,
}

impl Md3NavigationSurfaceTransition {
    /// Duration of the rail expand/collapse animation.
    pub(super) const DURATION_SECS: f32 = 0.2;

    /// Creates a settled transition at the requested expansion state.
    pub(super) const fn settled(expanded: bool) -> Self {
        let progress = if expanded { 1.0 } else { 0.0 };
        Self {
            progress,
            target: progress,
            duration: Self::DURATION_SECS,
        }
    }

    /// Advances the transition and returns the current raw controller progress.
    ///
    /// The raw value is the linear `AnimationController` value; callers apply
    /// `Curves.easeInOut` when sampling the width and label fade, exactly like
    /// Flutter's `_extendedAnimation`. A zero or non-finite frame delta
    /// freezes the controller (no time passed, no motion); Reduced Motion
    /// still snaps to the target in the same frame.
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool, expanded: bool) -> f32 {
        self.target = if expanded { 1.0 } else { 0.0 };
        if reduced_motion {
            self.progress = self.target;
            return self.progress;
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return self.progress;
        }
        let step = (dt_secs / self.duration).clamp(0.0, 1.0);
        if (self.progress - self.target).abs() <= f32::EPSILON {
            return self.progress;
        }
        if self.progress < self.target {
            self.progress = (self.progress + step).min(self.target);
        } else {
            self.progress = (self.progress - step).max(self.target);
        }
        self.progress
    }

    /// Returns the current raw controller progress, `0.0` collapsed to `1.0` expanded.
    pub(super) const fn progress(self) -> f32 {
        self.progress
    }
}

/// In-flight slide of a navigation drawer.
///
/// Flutter's `DrawerController` fits the drawer into its slot with
/// `Align(widthFactor: _controller.value)` and settles over
/// `_kBaseSettleDuration = 246 ms` (`material/drawer.dart:68`, `:694-713`).
///
/// The crate expresses the reveal through the configured
/// [`Md3NavigationDrawerRevealMode`] (md-nav WP-15, NAV-13; md-nav WP-21-1,
/// NAV-01). By default ([`Md3NavigationDrawerRevealMode::Translation`]) the
/// panel translates by the remaining width at constant layout width,
/// painting Flutter's inner-align geometry at every progress.
///
/// With [`Md3NavigationDrawerRevealMode::WidthFactor`] the allocated panel
/// width itself follows the progress (`progress × width_dp` on the panel
/// `Node`, see [`drawer_reveal_width_dp`]); with
/// [`Md3NavigationDrawerRevealMode::Squeeze`] the reveal is a
/// `UiTransform` `scale.x` at constant layout width (see
/// [`drawer_reveal_transform`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3NavigationDrawerTransition {
    /// Current reveal progress, `0.0` closed and `1.0` open.
    pub(super) progress: f32,
    /// Reveal progress the transition is heading towards.
    pub(super) target: f32,
    /// Current settle velocity in progress units per second.
    ///
    /// Flutter settles the drawer with `AnimationController.fling`, a
    /// velocity-dependent spring (`_kFlingSpringDescription`); the crate
    /// evaluates the equivalent critically damped response analytically so
    /// large frame steps stay stable.
    pub(super) velocity: f32,
    /// Whether a pointer drag currently owns the panel position.
    pub(super) dragging: bool,
    /// Windowed release-velocity estimate of the current drag, shared with
    /// the containment sheets/carousels.
    ///
    /// Samples are recorded in progress units, so
    /// [`WindowedVelocity::velocity_dp_s`] reads in progress units per
    /// second here (the field's `dp` naming follows the shared type).
    pub(super) drag_velocity: WindowedVelocity,
    /// Configured drawer width in dp (md-nav WP-3, NAV-F6): the reveal
    /// allocation (md-nav WP-21-1, NAV-01), the slide translation, the
    /// drag progress conversion, and the fling threshold all divide by
    /// it, so a `.width_dp(240)` drawer reveals and drags over 240 dp
    /// instead of Flutter's default 304 dp.
    pub(super) width_dp: f32,
    /// Where a drag begins (md-nav WP-3, NAV-F6): Flutter's
    /// `DragStartBehavior` (`material/drawer.dart:335,363-383`).
    pub(super) drag_start_behavior: DragStartBehavior,
    /// How the panel reveal is painted (md-nav WP-15, NAV-13): the
    /// settle and drag progress above are mode-agnostic; the surface
    /// sync maps them through [`drawer_reveal_transform`] each frame.
    pub(super) reveal_mode: Md3NavigationDrawerRevealMode,
}

impl Md3NavigationDrawerTransition {
    /// Natural frequency of the critically damped settle, in radians/second.
    ///
    /// Flutter's `AnimationController.fling` runs a critically damped
    /// spring with stiffness 500 and mass 1
    /// (`animation_controller.dart:40-43`), so omega is sqrt(500) ≈ 22.36
    /// — a full-width settle then reaches the controller's 0.01 distance
    /// tolerance at about `_kBaseSettleDuration = 246 ms`
    /// (`drawer.dart:68`).
    pub(super) const OMEGA: f32 = 22.36068;
    /// Fling kick applied when the open target flips (Flutter `fling(±1.0)`).
    pub(super) const FLING_VELOCITY: f32 = 1.0;

    /// Creates a settled transition at the requested open state for a
    /// drawer of `width_dp` whose drags start per `drag_start_behavior`
    /// and whose panel reveals per `reveal_mode` (md-nav WP-15, NAV-13;
    /// builder default [`Md3NavigationDrawerRevealMode::Translation`]).
    pub(super) const fn settled(
        open: bool,
        width_dp: f32,
        drag_start_behavior: DragStartBehavior,
        reveal_mode: Md3NavigationDrawerRevealMode,
    ) -> Self {
        let progress = if open { 1.0 } else { 0.0 };
        Self {
            progress,
            target: progress,
            velocity: 0.0,
            dragging: false,
            drag_velocity: WindowedVelocity {
                velocity_dp_s: 0.0,
                samples: [(0.0, 0.0); 3],
                sample_count: 0,
            },
            width_dp: sanitize_drawer_width_dp(width_dp),
            drag_start_behavior,
            reveal_mode,
        }
    }

    /// Returns the configured reveal mode (md-nav WP-15, NAV-13).
    pub(super) const fn reveal_mode(self) -> Md3NavigationDrawerRevealMode {
        self.reveal_mode
    }

    /// Returns the configured drawer width in dp, sanitised (see
    /// [`Self::settled`]): the slide offset and drag conversion divide
    /// by it.
    pub(super) const fn width_dp(self) -> f32 {
        sanitize_drawer_width_dp(self.width_dp)
    }

    /// Advances the slide and returns the current progress.
    ///
    /// A zero or non-finite frame delta freezes the settle (no time passed,
    /// no motion); Reduced Motion snaps to the target in the same frame.
    /// While a drag owns the panel the progress is held where the pointer
    /// put it, so releasing resumes from exactly that position.
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool, open: bool) -> f32 {
        if self.dragging {
            self.target = self.progress;
            return self.progress;
        }
        let desired: f32 = if open { 1.0 } else { 0.0 };
        if desired.to_bits() != self.target.to_bits() {
            self.target = desired;
            // Flutter's `open()`/`close()` call `fling(±1.0)`: restart the
            // settle with at least the fling velocity towards the new target.
            self.velocity = if desired > self.progress {
                self.velocity.max(Self::FLING_VELOCITY)
            } else {
                self.velocity.min(-Self::FLING_VELOCITY)
            };
        }
        if reduced_motion {
            self.progress = self.target;
            self.velocity = 0.0;
            return self.progress;
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return self.progress;
        }
        // Critically damped analytic step (stable for any frame delta):
        // x(t) = (x0 + (v0 + ω·x0)·t)·e^(−ωt), v(t) = (v0 − ω·(v0 + ω·x0)·t)·e^(−ωt).
        let x0 = self.progress - self.target;
        let v0 = self.velocity;
        let b = f32::mul_add(Self::OMEGA, x0, v0);
        let decay = (-Self::OMEGA * dt_secs).exp();
        let x = b.mul_add(dt_secs, x0) * decay;
        let v = (Self::OMEGA * b).mul_add(-dt_secs, v0) * decay;
        self.progress = (self.target + x).clamp(0.0, 1.0);
        self.velocity = v;
        if (self.progress - self.target).abs() < 0.002 && self.velocity.abs() < 0.05 {
            self.progress = self.target;
            self.velocity = 0.0;
        }
        self.progress
    }

    /// Returns the current reveal progress, `0.0` closed to `1.0` open.
    pub(super) const fn progress(self) -> f32 {
        self.progress
    }

    /// Moves the panel by one pointer-drag event and returns whether the
    /// half-way threshold (`drawerCallback`) reports the drawer open.
    ///
    /// Shared by the panel drag and the closed drawer's edge strip so both
    /// gestures drive the same settle state.
    ///
    /// `delta_dp` is the event's incremental travel and `distance_dp` its
    /// total travel from the down position (both already sign-adjusted for
    /// direction).
    ///
    /// The configured [`Self::drag_start_behavior`] selects between them on
    /// the first event (md-nav WP-3, NAV-F6, simplified): `Down` replays the
    /// total `distance_dp` including the pre-acceptance travel, while Flutter's
    /// default `Start` debits it and applies only `delta_dp`.
    ///
    /// Bevy delivers no separate arena-win callback, so the first
    /// `PointerDrag` event stands in for the acceptance point.
    pub(super) fn drag_by(&mut self, delta_dp: f32, distance_dp: f32, dt_secs: f32) -> bool {
        let first_event = !self.dragging;
        if first_event {
            // First event of a gesture: drop the previous gesture's window,
            // like the carousel's drag-start reset.
            self.drag_velocity.reset();
        }
        self.dragging = true;
        let effective_dp = if first_event && self.drag_start_behavior == DragStartBehavior::Down {
            distance_dp
        } else {
            delta_dp
        };
        let delta_progress = effective_dp / self.width_dp();
        self.progress = (self.progress + delta_progress).clamp(0.0, 1.0);
        // Windowed estimate (last three samples, as sheets/carousels), so one
        // coarse drag event cannot fling the drawer on its own. A zero or
        // non-finite frame delta (headless/manual clocks that never advance
        // `Time` between pointer events) records over a nominal 100 ms step:
        // for a single-sample drag that reproduces the previous
        // `delta * 10` fallback exactly, so manual-clock hosts keep their
        // fling estimate instead of reading a stale zero velocity.
        let effective_dt_secs = if dt_secs.is_finite() && dt_secs > f32::EPSILON {
            dt_secs
        } else {
            0.1
        };
        self.drag_velocity.record(delta_progress, effective_dt_secs);
        self.velocity = self.drag_velocity.velocity_dp_s.clamp(-6.0, 6.0);
        self.progress > 0.5
    }

    /// Releases a pointer drag and returns the settle target: fast flings
    /// follow the velocity, slow releases settle to the nearer side
    /// (`drawer.dart › _settle`).
    pub(super) fn end_drag(&mut self) -> bool {
        self.dragging = false;
        if self.velocity.abs() >= DRAWER_MIN_FLING_DP_PER_SEC / self.width_dp() {
            self.velocity > 0.0
        } else {
            self.progress >= 0.5
        }
    }
}

/// Resolves the allocated panel width in dp for a drawer reveal
/// `progress` (`0.0` closed, `1.0` open) under `reveal_mode`
/// (md-nav WP-21-1, NAV-01).
///
/// [`Md3NavigationDrawerRevealMode::WidthFactor`] is Flutter's
/// `Align(widthFactor: _controller.value)` allocation
/// (`material/drawer.dart:721-730`): the panel's allocated width is
/// `progress × width_dp` from the docked edge, so the surface sync writes it
/// onto the panel `Node` and Taffy re-lays the content out in the factored
/// width.
///
/// The default [`Md3NavigationDrawerRevealMode::Translation`] (and
/// [`Md3NavigationDrawerRevealMode::Squeeze`]) allocate the full width
/// constantly and paint the reveal through [`UiTransform`] instead (see
/// [`drawer_reveal_transform`]).
///
/// Non-finite progress reads as closed and the width sanitises like
/// [`sanitize_drawer_width_dp`].
pub(super) const fn drawer_reveal_width_dp(
    progress: f32,
    width_dp: f32,
    reveal_mode: Md3NavigationDrawerRevealMode,
) -> f32 {
    let width_dp = sanitize_drawer_width_dp(width_dp);
    let progress = fraction_or(progress, 0.0);
    match reveal_mode {
        Md3NavigationDrawerRevealMode::WidthFactor => progress * width_dp,
        Md3NavigationDrawerRevealMode::Translation | Md3NavigationDrawerRevealMode::Squeeze => {
            width_dp
        }
    }
}

/// Maps a drawer reveal `progress` (`0.0` closed, `1.0` open) to the
/// panel [`UiTransform`] for `reveal_mode` (md-nav WP-15, NAV-13;
/// md-nav WP-21-1, NAV-01).
///
/// Flutter allocates `progress × width` from the docked edge and aligns the
/// panel inside it (`Align(widthFactor:)` between the outer dock alignment and
/// the inner opposite alignment, `material/drawer.dart:721-730`, `:642-645`).
///
/// [`Md3NavigationDrawerRevealMode::WidthFactor`] needs no
/// transform at all: the reveal lives in the allocated width (see
/// [`drawer_reveal_width_dp`]), so this mapping is the identity and the content
/// re-lays out instead of sliding or distorting.
///
/// [`Md3NavigationDrawerRevealMode::Translation`] reproduces the crate's
/// established slide: the panel translates by the remaining width, so a closed
/// drawer rests exactly one width off its docked edge.
///
/// [`Md3NavigationDrawerRevealMode::Squeeze`] instead scales the panel
/// horizontally by the progress at constant layout width. Bevy scales a node
/// about its top-left corner, so a right-docked panel additionally translates
/// by the remaining width to keep its outer edge anchored at the docked edge; a
/// left-docked panel needs no translation.
///
/// All modes agree at the settled ends (`1.0` → identity, `0.0` → fully hidden
/// by the surface sync's display rule); non-finite progress reads as closed and
/// the width sanitises like [`sanitize_drawer_width_dp`].
pub(super) const fn drawer_reveal_transform(
    progress: f32,
    width_dp: f32,
    from_left: bool,
    reveal_mode: Md3NavigationDrawerRevealMode,
) -> UiTransform {
    let width_dp = sanitize_drawer_width_dp(width_dp);
    let progress = fraction_or(progress, 0.0);
    let remaining_dp = (1.0 - progress) * width_dp;
    let (translation_x_dp, scale_x) = match reveal_mode {
        Md3NavigationDrawerRevealMode::WidthFactor => (0.0, 1.0),
        Md3NavigationDrawerRevealMode::Translation => {
            let offset = if from_left {
                -remaining_dp
            } else {
                remaining_dp
            };
            (offset, 1.0)
        }
        Md3NavigationDrawerRevealMode::Squeeze => {
            let anchor_offset = if from_left { 0.0 } else { remaining_dp };
            (anchor_offset, progress)
        }
    };
    UiTransform {
        translation: Val2::new(Val::Px(translation_x_dp), Val::ZERO),
        scale: Vec2::new(scale_x, 1.0),
        rotation: Rot2::IDENTITY,
    }
}

/// Per-destination selection animation of a navigation bar or rail item.
///
/// Mirrors Flutter's `_SelectableAnimatedBuilder` controllers: each
/// destination owns an `AnimationController` (500 ms for the bar, 200 ms for
/// the rail) that is forwarded/reversed from its *current* value when the
/// selection changes, so an interruption continues without a jump.
///
/// The separate 100 ms fade controller drives the indicator opacity.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3DestinationSelectionAnimation {
    /// Raw controller value, `0.0` unselected to `1.0` selected.
    pub(super) progress: f32,
    /// Indicator fade value, `0.0` transparent to `1.0` opaque.
    pub(super) fade: f32,
    /// Duration of one full selection transition in seconds.
    pub(super) duration_secs: f32,
    /// Resting pill width in density-independent pixels.
    pub(super) pill_width_dp: f32,
    /// Whether the pill currently carries its theme token binding.
    pub(super) pill_token_active: bool,
    /// Whether the destination is disabled (selection visuals stay frozen).
    pub(super) disabled: bool,
    /// Curve direction locked for the current label episode.
    ///
    /// Flutter's label `CurvedAnimation` uses the emphasized curve forward
    /// and its flip in reverse, keeping the active curve until the episode
    /// completes so an interruption never jumps.
    pub(super) forward_curve: bool,
    /// Target of the current episode (for curve locking).
    pub(super) last_target: f32,
    /// Cached label-layout value for the locked curve.
    pub(super) label_eased: f32,
}

impl Md3DestinationSelectionAnimation {
    /// Creates a settled animation at the requested selection state.
    pub(super) const fn settled(
        selected: bool,
        duration_secs: f32,
        pill_width_dp: f32,
        disabled: bool,
    ) -> Self {
        let value = if selected { 1.0 } else { 0.0 };
        Self {
            progress: value,
            fade: value,
            duration_secs,
            pill_width_dp,
            pill_token_active: selected && !disabled,
            disabled,
            forward_curve: selected,
            last_target: value,
            label_eased: value,
        }
    }

    /// Advances both controllers towards the selection target.
    ///
    /// A zero or non-finite frame delta freezes both controllers; Reduced
    /// Motion snaps them to the target in the same frame.
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool, selected: bool) {
        let target: f32 = if selected { 1.0 } else { 0.0 };
        if target.to_bits() != self.last_target.to_bits() {
            // A flip from a settled state starts a new curve episode; a
            // mid-flight interruption keeps the locked curve until the
            // episode completes (Flutter's `_CurvedAnimationBuilder`).
            if self.progress.to_bits() == self.last_target.to_bits() {
                self.forward_curve = selected;
            }
            self.last_target = target;
            // WP-3 (N-21): the bar runs the 100 ms fade with
            // `alwaysDoFullAnimation: true`
            // (`navigation_bar.dart:866,1267-1269`), so a target flip
            // restarts the fade from the opposite end instead of
            // continuing from the current value.
            self.fade = 1.0 - target;
        }
        if reduced_motion {
            self.progress = target;
            self.fade = target;
            self.label_eased = target;
            self.forward_curve = selected;
            return;
        }
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return;
        }
        if self.duration_secs > 0.0 {
            self.progress = move_towards(self.progress, target, dt_secs / self.duration_secs);
        } else {
            self.progress = target;
        }
        self.fade = move_towards(
            self.fade,
            target,
            dt_secs / NAVIGATION_INDICATOR_FADE_DURATION_SECS,
        );
        // Accumulated step dust (e.g. 1.0 - 5 * 0.2 = 3e-8) must not hold the
        // settled state hostage: Flutter's controller lands exactly on its
        // bounds, and the settled pill/label branches key off equality.
        if (self.progress - target).abs() <= 1e-6 {
            self.progress = target;
        }
        if (self.fade - target).abs() <= 1e-6 {
            self.fade = target;
        }
        if self.progress.to_bits() == target.to_bits() {
            self.label_eased = target;
            self.forward_curve = selected;
        } else if self.forward_curve {
            self.label_eased = curves_ease_in_out_cubic_emphasized(self.progress);
        } else {
            self.label_eased = 1.0 - curves_ease_in_out_cubic_emphasized(1.0 - self.progress);
        }
    }

    /// Returns the label-layout value: the emphasized curve forward, its
    /// flip in reverse (`Curves.easeInOutCubicEmphasized.flipped`).
    pub(super) const fn label_eased(self) -> f32 {
        self.label_eased
    }

    /// Returns the eased selection value (`easeInOutCubicEmphasized`).
    pub(super) fn eased(self) -> f32 {
        curves_ease_in_out_cubic_emphasized(self.progress)
    }

    /// Returns the indicator scale: `0` dismissed, otherwise `0.4 → 1.0`
    /// along the emphasized curve (`navigation_bar.dart:845-858`).
    pub(super) fn scale(self) -> f32 {
        if self.progress <= 0.0 {
            0.0
        } else {
            0.6f32.mul_add(self.eased(), 0.4)
        }
    }

    /// Returns `true` when both controllers reached the selected state.
    pub(super) const fn is_settled_selected(self) -> bool {
        self.progress >= 1.0 && self.fade >= 1.0
    }

    /// Returns `true` when both controllers reached the unselected state.
    pub(super) const fn is_settled_unselected(self) -> bool {
        self.progress <= 0.0 && self.fade <= 0.0
    }
}

/// In-flight horizontal scroll that brings the selected tab into view.
///
/// Flutter's scrollable `TabBar` animates its `ScrollController` to the
/// *centred* offset of the active tab over `kTabScrollDuration = 300 ms` with
/// `Curves.ease` (`material/tabs.dart:1798-1834`). The crate keeps the same
/// interpolation on the strip so drags keep owning the offset while a
/// selection animates.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent strip-scroll activity flags (initialized/cancelled/dragging/springing) mirroring the drag, centring, and spring-back states"
)]
pub(crate) struct Md3TabStripScroll {
    /// Offset at the start of the current selection scroll.
    pub(super) from: f32,
    /// Offset the scroll is heading towards.
    pub(super) to: f32,
    /// Elapsed time of the current scroll in seconds.
    pub(super) elapsed: f32,
    /// Index that seeded the current scroll target.
    pub(super) last_index: usize,
    /// Whether the strip already adopted its initial offset.
    pub(super) initialized: bool,
    /// Content width seen on the previous frame (resize re-centring).
    pub(super) last_content_width: f32,
    /// Content width that the layout measured, if the host declared none.
    pub(super) measured_content_width: f32,
    /// Viewport width seen on the previous frame.
    pub(super) last_viewport_width: f32,
    /// Whether a pointer drag cancelled the selection scroll.
    ///
    /// While set, viewport changes only clamp the user's offset instead of
    /// re-centring; the next selection change clears the cancellation.
    pub(super) cancelled: bool,
    /// Whether a pointer drag currently owns the strip offset (md-nav
    /// WP-12, NAV-15/NAV-11): the first drag event of a gesture uses it
    /// to apply [`DragStartBehavior::Down`]'s total-distance replay, and
    /// the drag-end observer clears it to start a bouncing spring-back.
    pub(super) dragging: bool,
    /// Whether a bouncing overscroll is springing back to its edge
    /// (md-nav WP-12, NAV-15), sampled from the foundation
    /// `ScrollSpringSimulation` in the strip advance system.
    pub(super) spring_active: bool,
    /// Overscrolled offset the running spring-back started from.
    pub(super) spring_from: f32,
    /// Legal edge offset the spring-back settles on (`0` or `max_offset`).
    pub(super) spring_target: f32,
    /// Elapsed time of the running spring-back in seconds.
    pub(super) spring_elapsed: f32,
    /// Wall time accrued while a `TickerMode` gate muted the strip's
    /// selection-centring scroll (ANIM-15/MOT-01); drained into
    /// `elapsed` on the resume frame.
    pub(super) muted_elapsed_secs: f32,
}

impl Md3TabStripScroll {
    /// Creates an uninitialised scroll seeded with `selected_index`.
    pub(super) const fn new(selected_index: usize) -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            elapsed: TAB_INDICATOR_DURATION.as_secs_f32(),
            last_index: selected_index,
            initialized: false,
            last_content_width: 0.0,
            measured_content_width: 0.0,
            last_viewport_width: 0.0,
            cancelled: false,
            dragging: false,
            spring_active: false,
            spring_from: 0.0,
            spring_target: 0.0,
            spring_elapsed: 0.0,
            muted_elapsed_secs: 0.0,
        }
    }
}

/// Last tab visuals applied to a strip.
///
/// The tab advance system compares `Md3TabsState` against this record every
/// frame, so programmatic replacement of the state (the one path the
/// activation observers cannot see) repaints through the exact same sync as
/// a click — one robust path instead of observer-only bookkeeping.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3TabsVisualSync {
    /// Selected index the visuals currently reflect.
    pub(super) selected_index: usize,
    /// Variant the visuals currently reflect.
    pub(super) variant: Md3TabsVariant,
    /// Scrollable flag the visuals currently reflect.
    pub(super) scrollable: bool,
    /// Fractional pager value the visuals currently reflect (WP-7).
    pub(super) fractional_value: Option<f32>,
}

/// Duration of the tab active-indicator animation.
///
/// Flutter drives the indicator rect from the `TabController` animation and
/// defaults that controller to `kTabScrollDuration = 300 ms`
/// (`material/constants.dart:51`, `material/tab_controller.dart:119`), using
/// `Curves.ease` (`TabController.animateTo`, `tab_controller.dart:262`).
///
/// The Material motion token table maps the same duration to `Medium2`; the
/// `Standard` easing token is the crate's closest equivalent of `Curves.ease`.
pub(super) const TAB_INDICATOR_DURATION: DurationToken = DurationToken::Medium2;
// The single easing shared by the indicator rect, the label colour blend,
// and the scrollable strip scroll: Flutter's `Curves.ease`
// (foundation `EasingCurve::Ease`, `TabController.animateTo`).
//
// All three are sampled from the same 300 ms progress value, so at any
// instant the indicator, the labels, and the strip sit at the same fraction
// of their travel.

/// Colour source for one tab active-indicator node.
///
/// Tab indicators deliberately do not carry `ThemeBackgroundColor`: the
/// active colour is animated, and a theme token would be re-applied verbatim
/// by `sync_theme_colors_system` on every frame.
///
/// Keeping the role on the indicator lets the animation system resolve the
/// current scheme (and react to theme changes) while the fill is in flight.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3TabIndicatorFill {
    /// Semantic role the indicator fill resolves each frame.
    pub(super) token: SemanticToken,
}

/// In-flight colour interpolation of one tab active indicator.
///
/// Selection now physically slides the indicator (see
/// [`Md3TabIndicatorSlide`]); this component remains the theme-change path: a
/// role change fades the painted fill instead of snapping it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3TabIndicatorColorAnimation {
    /// Colour the interpolation starts from.
    pub(super) from: Color,
    /// Colour the interpolation heads towards.
    pub(super) to: Color,
    /// Elapsed time of the interpolation in seconds.
    pub(super) elapsed_secs: f32,
    /// Duration of the interpolation in seconds.
    pub(super) duration_secs: f32,
}

impl Md3TabIndicatorColorAnimation {
    /// Returns the eased colour for the current frame.
    pub(super) fn color(&self) -> Color {
        if self.duration_secs <= 0.0 {
            return self.to;
        }
        let progress = (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0);
        self.from.mix(&self.to, curves_ease(progress))
    }

    /// Returns `true` once the interpolation reached its end state.
    pub(super) fn is_settled(&self) -> bool {
        self.duration_secs <= 0.0 || self.elapsed_secs >= self.duration_secs
    }
}

/// In-flight slide of the tab active indicator from one tab to another.
///
/// Flutter's `TabController` animates a fractional index value with
/// `Curves.ease` over `kTabScrollDuration = 300 ms`, and the painter lerps the
/// rect between the two tabs adjacent to that fractional value
/// (`material/tabs.dart` › `_IndicatorPainter._applyLinearEffect`).
///
/// The crate mirrors the fractional model: [`Self::from_value`] is the
/// fractional position captured when the slide (re)started, so interrupting
/// A→B with a selection of C continues the controller value from the
/// current interpolated position. The elastic rect itself re-anchors
/// on the previous tab's rect exactly like Flutter's
/// `indexIsChanging` branch (`tab_layout.rs` ›
/// `indicator_rect_elastic_tap`).
///
/// Each frame re-samples `from_value + (to_index − from_value)·ease(t)` and
/// lerps between the adjacent tabs around that value, which also makes
/// multi-tab jumps pass through every intermediate tab.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3TabIndicatorSlide {
    /// Fractional tab position when this slide (re)started.
    pub(super) from_value: f32,
    /// Previous tab index (`TabController.previousIndex`) when this
    /// slide (re)started: the tap-initiated elastic effect lerps
    /// directly between this tab's rect and `to_index`'s rect, across
    /// however many tabs the jump spans (`material/tabs.dart` ›
    /// `_IndicatorPainter._applyElasticEffect`).
    pub(super) from_index: usize,
    /// Index of the tab the indicator is heading towards.
    pub(super) to_index: usize,
    /// Elapsed time of the slide in seconds.
    pub(super) elapsed_secs: f32,
    /// Duration of the slide in seconds.
    pub(super) duration_secs: f32,
    /// Primary or secondary indicator geometry.
    pub(super) variant: Md3TabsVariant,
    /// Linear or elastic rect interpolation.
    pub(super) mode: Md3TabIndicatorAnimation,
    /// Whether tab indices increase right-to-left (RTL mirroring).
    pub(super) rtl: bool,
    /// Indicator size trimming (WP-7, N-16).
    pub(super) size: Option<super::model::Md3TabIndicatorSize>,
    /// Horizontal label padding the slide geometry was captured with
    /// (md-nav WP-12, NAV-14): the secondary inset and the deflated
    /// indicator width must keep using the padding the strip was
    /// spawned/configured with, not a re-read style.
    pub(super) label_padding_dp: f32,
    /// Horizontal indicator padding the slide geometry was captured
    /// with (md-nav WP-12, NAV-14).
    pub(super) indicator_padding_x_dp: f32,
}

impl Md3TabIndicatorSlide {
    /// Returns the current fractional tab position of this slide.
    pub(super) fn current_value(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return usize_to_f32(self.to_index);
        }
        let progress = (self.elapsed_secs / self.duration_secs).clamp(0.0, 1.0);
        let eased = curves_ease(progress);
        (usize_to_f32(self.to_index) - self.from_value).mul_add(eased, self.from_value)
    }
}

/// Ease-out sine used for the elastic indicator's decelerating edge
/// (`decelerateInterpolation`, `tabs.dart:673`).
pub(super) fn elastic_decelerate(fraction: f32) -> f32 {
    (fraction.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).sin()
}

/// Ease-in sine used for the elastic indicator's accelerating edge
/// (`accelerateInterpolation`, `tabs.dart:678`).
pub(super) fn elastic_accelerate(fraction: f32) -> f32 {
    1.0 - (fraction.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()
}

/// In-flight colour blend of a tab label or icon.
///
/// Flutter's `_TabStyle` lerps the label colour from the old role to the new
/// one with the `TabController` animation (`material/tabs.dart` ›
/// `_TabStyle._resolveWithLabelColor`).
///
/// The node keeps its `ThemeTextColor` token so theme changes still resolve
/// correctly; the rendered [`TextColor`] is blended by the state-layer system,
/// which runs after [`crate::foundations::theme::sync_theme_colors_system`]
/// and therefore owns the final colour for the duration of the blend.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Md3TabTextAnimation {
    /// Colour the blend starts from.
    pub(super) from: Color,
    /// Semantic role the blend heads towards.
    pub(super) token: SemanticToken,
    /// Elapsed time of the blend in seconds.
    pub(super) elapsed_secs: f32,
    /// Duration of the blend in seconds.
    pub(super) duration_secs: f32,
}

/// Returns whether the pill token binding must be (re)installed after
/// `apply_destination_pill_visual` ran for this animation snapshot.
pub(super) const fn pill_token_active_after(animation: &Md3DestinationSelectionAnimation) -> bool {
    animation.is_settled_selected()
}

/// Advances tab label/icon colour blends under the `TickerMode` gate
/// (ANIM-15/MOT-01): muted labels accrue wall time without rewriting
/// `TextColor` or removing the blend; the resume frame paints the accrued
/// position.
pub(super) fn sync_tab_text_animations(
    tab_texts: &mut Query<(Entity, &mut Md3TabTextAnimation, &mut TextColor)>,
    scheme: &Md3ColorScheme,
    reduced_motion: bool,
    delta_secs: f32,
    ticker_gate: &TickerGate,
    commands: &mut Commands,
) {
    for (entity, mut animation, mut color) in tab_texts {
        let target = scheme.color(animation.token);
        if !ticker_gate.allows(entity) {
            if delta_secs.is_finite() && delta_secs > 0.0 {
                animation.elapsed_secs =
                    (animation.elapsed_secs + delta_secs).min(animation.duration_secs);
            }
            continue;
        }
        if reduced_motion || animation.duration_secs <= 0.0 {
            if color.0 != target {
                color.0 = target;
            }
            commands
                .entity(entity)
                .remove::<(Md3TabTextAnimation, ThemeTextColorAnimated)>();
            continue;
        }
        if delta_secs.is_finite() && delta_secs > 0.0 {
            animation.elapsed_secs =
                (animation.elapsed_secs + delta_secs).min(animation.duration_secs);
        }
        let progress = (animation.elapsed_secs / animation.duration_secs).clamp(0.0, 1.0);
        let eased = curves_ease(progress);
        let next = if progress >= 1.0 {
            target
        } else {
            animation.from.mix(&target, eased)
        };
        if color.0 != next {
            color.0 = next;
        }
        if progress >= 1.0 {
            commands
                .entity(entity)
                .remove::<(Md3TabTextAnimation, ThemeTextColorAnimated)>();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Md3DestinationSelectionAnimation;
    use super::{drawer_reveal_transform, drawer_reveal_width_dp};
    use crate::components::navigation::destinations::model::Md3NavigationDrawerRevealMode;
    use bevy::ui::Val;

    #[test]
    fn wp15_reveal_transform_matrix() {
        // Flutter `Align(widthFactor: _controller.value)`
        // (`material/drawer.dart:725`): at half progress a 304 dp panel
        // occupies 152 dp from the docked edge; the crate's default
        // translation slide and the opt-in squeeze agree on the ends.
        let translation = Md3NavigationDrawerRevealMode::Translation;
        let squeeze = Md3NavigationDrawerRevealMode::Squeeze;

        let left = drawer_reveal_transform(0.5, 304.0, true, translation);
        assert_eq!(left.translation.x, Val::Px(-152.0));
        assert_eq!(left.scale.x, 1.0);

        let right = drawer_reveal_transform(0.5, 304.0, false, translation);
        assert_eq!(right.translation.x, Val::Px(152.0));
        assert_eq!(right.scale.x, 1.0);

        let squeezed_left = drawer_reveal_transform(0.5, 304.0, true, squeeze);
        assert_eq!(squeezed_left.translation.x, Val::Px(0.0));
        assert_eq!(squeezed_left.scale.x, 0.5);
        assert_eq!(squeezed_left.scale.y, 1.0);

        // Right-docked squeeze anchors at the right edge: the remaining
        // width shifts the top-left-scaled panel back to the edge.
        let squeezed_right = drawer_reveal_transform(0.5, 304.0, false, squeeze);
        assert_eq!(squeezed_right.translation.x, Val::Px(152.0));
        assert_eq!(squeezed_right.scale.x, 0.5);

        for mode in [translation, squeeze] {
            let open = drawer_reveal_transform(1.0, 304.0, true, mode);
            assert_eq!(open.translation.x, Val::Px(0.0), "open ends coincide");
            assert_eq!(open.scale.x, 1.0, "open ends coincide");
        }
        assert_eq!(
            drawer_reveal_transform(0.0, 304.0, true, translation)
                .translation
                .x,
            Val::Px(-304.0)
        );
        let closed_squeeze = drawer_reveal_transform(0.0, 304.0, true, squeeze);
        assert_eq!(closed_squeeze.translation.x, Val::Px(0.0));
        assert_eq!(closed_squeeze.scale.x, 0.0);

        // Sanitising: non-finite progress reads closed, a non-positive
        // width falls back to Flutter's 304 dp (`drawer.dart:61`).
        let fallback = drawer_reveal_transform(f32::NAN, 0.0, true, translation);
        assert_eq!(fallback.translation.x, Val::Px(-304.0));
    }

    #[test]
    fn wp21_width_factor_allocates_progress_times_width() {
        // NAV-01 (md-nav WP-21-1): Flutter's inner
        // `Align(widthFactor: _controller.value)` (`drawer.dart:725`)
        // allocates `progress × 304` from the docked edge. The default
        // WidthFactor mode writes that onto the panel `Node` (relayout,
        // no distortion) and leaves the transform at identity in both
        // dock directions; the opt-in modes keep constant allocation.
        let width_factor = Md3NavigationDrawerRevealMode::WidthFactor;
        // Parity #346: the default reveal is Translation (Flutter's
        // inner-align painting); WidthFactor is an explicit mode whose
        // allocation math this test pins.
        assert_eq!(
            Md3NavigationDrawerRevealMode::default(),
            Md3NavigationDrawerRevealMode::Translation
        );
        assert!(width_factor.is_width_factor());
        assert!(!width_factor.is_translation());
        assert!(!width_factor.is_squeeze());

        assert_eq!(drawer_reveal_width_dp(0.5, 304.0, width_factor), 152.0);
        assert_eq!(drawer_reveal_width_dp(1.0, 304.0, width_factor), 304.0);
        assert_eq!(drawer_reveal_width_dp(0.0, 304.0, width_factor), 0.0);
        // Custom width (`Drawer.width`, `drawer.dart:276`) scales along.
        assert_eq!(drawer_reveal_width_dp(0.5, 240.0, width_factor), 120.0);
        // Opt-in modes allocate the full width at every progress.
        assert_eq!(
            drawer_reveal_width_dp(0.5, 304.0, Md3NavigationDrawerRevealMode::Translation),
            304.0
        );
        assert_eq!(
            drawer_reveal_width_dp(0.5, 304.0, Md3NavigationDrawerRevealMode::Squeeze),
            304.0
        );

        for from_left in [true, false] {
            let factored = drawer_reveal_transform(0.5, 304.0, from_left, width_factor);
            assert_eq!(
                factored.translation.x,
                Val::Px(0.0),
                "widthFactor never slides"
            );
            assert_eq!(factored.scale.x, 1.0, "widthFactor never distorts");
            assert_eq!(factored.scale.y, 1.0);
        }

        // Sanitising mirrors the transform mapping: non-finite progress
        // reads closed (0 dp allocated), non-positive width falls back
        // to Flutter's 304 dp (`drawer.dart:61`).
        assert_eq!(drawer_reveal_width_dp(f32::NAN, 304.0, width_factor), 0.0);
        assert_eq!(drawer_reveal_width_dp(0.5, 0.0, width_factor), 152.0);
    }

    #[test]
    fn wp3_fade_restarts_from_the_opposite_end_on_target_flip() {
        // Flutter bar fade: `alwaysDoFullAnimation: true` (100 ms), so a
        // flip discards the in-flight fade value (N-21).
        let mut anim = Md3DestinationSelectionAnimation::settled(true, 0.5, 64.0, false);
        anim.progress = 0.6;
        anim.fade = 0.7;
        anim.last_target = 1.0;
        anim.advance(0.01, false, false);
        // Restarted at 1.0 then stepped 0.01/0.1 towards 0: ~0.9, not the
        // continued 0.6 a mid-flight fade would have produced.
        assert!(
            (anim.fade - 0.9).abs() < 0.01,
            "fade restarted, got {}",
            anim.fade
        );
    }
}

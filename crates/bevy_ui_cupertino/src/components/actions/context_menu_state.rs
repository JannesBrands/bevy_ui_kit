//! State and animation timeline for the Cupertino context menu.
//!
//! Holds the staged preview and popup timeline, drag and fling handling,
//! and spawning of the action rows shown in the open menu.

use super::{
    AlignItems, BackgroundColor, CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP,
    CUPERTINO_CONTEXT_MENU_BACKGROUND, CUPERTINO_CONTEXT_MENU_DRAG_DAMPING,
    CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE, CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP,
    CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS, CUPERTINO_CONTEXT_MENU_DRAG_SHEET_FADE_SECS,
    CUPERTINO_CONTEXT_MENU_DRAG_SHEET_RETURN_SECS, CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD,
    CUPERTINO_CONTEXT_MENU_FLING_EXTRA_DY_DP, CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS,
    CUPERTINO_CONTEXT_MENU_MIN_FLING_VELOCITY_DP_S, CUPERTINO_CONTEXT_MENU_MIN_OPEN_SCALE,
    CUPERTINO_CONTEXT_MENU_OPEN_SCALE, CUPERTINO_CONTEXT_MENU_POPUP_SECS,
    CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS, CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT,
    CUPERTINO_CONTEXT_MENU_PREVIEW_OPEN_WEIGHT, CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP,
    CUPERTINO_CONTEXT_MENU_PREVIEW_SECS, CUPERTINO_CONTEXT_MENU_SEPARATOR,
    CUPERTINO_CONTEXT_MENU_TOTAL_SECS, ChildOf, Color, Commands, Component, CupertinoBgColor,
    CupertinoBorderColor, CupertinoContextMenuAction, CupertinoContextMenuPhase,
    CupertinoContextMenuScaledText, CupertinoContextMenuState, CupertinoContextMenuTextKind,
    CupertinoIconColor, CupertinoIconGlyph, CupertinoTextColor, CupertinoThemeData, Entity,
    FontSize, FontWeight, GestureDetector, InteractionDisabled, IntoUiElement, JustifyContent,
    MenuDrag, Node, Pickable, Styled, TabIndex, Text, TextColor, TextFont, UiRect, Val, Vec2,
    button_semantics, ease_in_back, ease_in_elastic, ease_out_back, ease_out_sine,
    on_context_menu_action_activated, on_context_menu_action_tap_cancelled,
    on_context_menu_action_tap_down, on_context_menu_action_tap_up,
};
use crate::components::content::CupertinoWidgetContent;
use bevy_ui_foundation::SafeAreaInsets;
use bevy_ui_foundation::numeric::finite_or;

impl CupertinoContextMenuState {
    /// Current phase of the staged transition.
    #[must_use]
    pub fn phase(&self) -> CupertinoContextMenuPhase {
        if self.timeline <= 0.0 {
            CupertinoContextMenuPhase::Closed
        } else if self.closing {
            CupertinoContextMenuPhase::Closing
        } else if self.timeline < CUPERTINO_CONTEXT_MENU_PREVIEW_SECS {
            CupertinoContextMenuPhase::Preview
        } else if self.timeline < CUPERTINO_CONTEXT_MENU_TOTAL_SECS {
            CupertinoContextMenuPhase::Menu
        } else {
            CupertinoContextMenuPhase::Open
        }
    }

    /// Returns `true` while the menu is mounted (any non-closed phase,
    /// including the reverse close animation).
    #[must_use]
    pub const fn is_mounted(&self) -> bool {
        self.timeline > 0.0
    }

    /// Returns `true` while a swipe pan is in progress on the open menu.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag.is_dragging()
    }

    /// Returns `true` while a non-dismissing swipe is springing back home.
    #[must_use]
    pub const fn is_drag_returning(&self) -> bool {
        self.drag.is_returning()
    }

    /// Returns `true` when the popup transition has completed.
    #[must_use]
    pub const fn is_fully_open(&self) -> bool {
        self.timeline >= CUPERTINO_CONTEXT_MENU_TOTAL_SECS && !self.closing
    }

    /// Preview-phase progress in `0.0..=1.0` (the unit-free value Flutter
    /// exposes as `animation.value / animationOpensAt` before the popup).
    #[must_use]
    pub fn preview_progress(&self) -> f32 {
        (self.timeline / CUPERTINO_CONTEXT_MENU_PREVIEW_SECS).clamp(0.0, 1.0)
    }

    /// Popup-phase progress in `0.0..=1.0`.
    #[must_use]
    pub fn popup_progress(&self) -> f32 {
        ((self.timeline - CUPERTINO_CONTEXT_MENU_PREVIEW_SECS) / CUPERTINO_CONTEXT_MENU_POPUP_SECS)
            .clamp(0.0, 1.0)
    }

    /// Overall progress in `0.0..=1.0`, matching Flutter's combined
    /// animation value (preview ends at
    /// [`crate::components::actions::CUPERTINO_CONTEXT_MENU_ANIMATION_OPENS_AT`]).
    #[must_use]
    pub fn overall_progress(&self) -> f32 {
        (self.timeline / CUPERTINO_CONTEXT_MENU_TOTAL_SECS).clamp(0.0, 1.0)
    }

    /// Scale of the anchor child during the preview growth.
    ///
    /// At rest the scale is `1.0`. Across the preview phase it grows
    /// to [`Self::open_scale`], following Flutter's decoy rect
    /// `TweenSequence` (`cupertino/context_menu.dart:689-711`).
    ///
    /// * A begin pause (weight
    ///   [`CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT`],
    ///   ≈133 ms of the 800 ms preview) holds the rest rect.
    /// * The rect then grows with `easeOutSine` (weight
    ///   [`CUPERTINO_CONTEXT_MENU_PREVIEW_OPEN_WEIGHT`]).
    ///
    /// During the popup phase the scale stays at the open target.
    ///
    /// On a close from the menu or open phase, it instead shrinks
    /// back to `1.0` over the 335 ms popup reverse. That reverse is
    /// shaped by `easeInBack`, exactly like Flutter's
    /// `_rectAnimatableReverse`
    /// (`cupertino/context_menu.dart:995-997,918`): the route reverse
    /// tweens the child rect from its scaled final rect back to the
    /// original rect, concurrently with the sheet.
    ///
    /// An early-release preview close, while the timeline is still
    /// in the preview segment, retraces the preview curve instead.
    ///
    /// The open target is the safe-area-clamped scale (see
    /// [`Self::open_scale_for`]), defaulting to
    /// [`CUPERTINO_CONTEXT_MENU_OPEN_SCALE`] without layout.
    #[must_use]
    pub fn child_scale(&self) -> f32 {
        if self.timeline <= 0.0 {
            return 1.0;
        }
        if self.timeline >= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS {
            if self.closing {
                return (self.open_scale - 1.0).mul_add(ease_in_back(self.popup_progress()), 1.0);
            }
            return self.open_scale;
        }
        let progress = self.preview_progress();
        let pause = CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT
            / (CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT
                + CUPERTINO_CONTEXT_MENU_PREVIEW_OPEN_WEIGHT);
        if progress <= pause {
            return 1.0;
        }
        let local = ((progress - pause) / (1.0 - pause)).clamp(0.0, 1.0);
        let eased = ease_out_sine(local);
        (self.open_scale - 1.0).mul_add(eased, 1.0)
    }

    /// Corner radius of the preview surface, in logical pixels.
    ///
    /// This is `12 * popup progress`, matching Flutter's default
    /// preview builder clip (`cupertino/context_menu.dart:461`) and
    /// the documented `Interval(animationOpensAt, 1.0)` radius tween
    /// (`:167-171`).
    ///
    /// The surface therefore stays square through the preview and
    /// rounds only as the popup phase runs, in both directions,
    /// since the popup progress retraces on close.
    #[must_use]
    pub fn preview_radius_dp(&self) -> f32 {
        CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP * self.popup_progress()
    }

    /// Strength of the preview end box shadow, in `0.0..=1.0`.
    ///
    /// The decoy decoration tween runs over
    /// `Interval(0, animationOpensAt)` of the combined animation
    /// (`cupertino/context_menu.dart:713-720`), i.e. linearly across
    /// the preview phase. It reaches the full end shadow
    /// (`0x40000000`, blur 10, spread 0.5) exactly as the popup phase
    /// begins.
    ///
    /// It stays at full strength while the popup phase runs forwards.
    ///
    /// On an early-release close it retraces with the preview
    /// progress. When closing from the menu or open phase, it
    /// instead fades with the popup progress over the 335 ms route
    /// reverse, concurrently with the preview radius and scale
    /// shrink. It reaches zero exactly as the timeline jumps closed.
    #[must_use]
    pub fn preview_shadow_factor(&self) -> f32 {
        if self.closing && self.timeline >= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS {
            self.popup_progress()
        } else {
            self.preview_progress()
        }
    }

    /// Safe-area-clamped open scale for a child rect.
    ///
    /// This mirrors Flutter's `_getScaleFactor`
    /// (`cupertino/context_menu.dart:436-448`): the largest scale
    /// that keeps the expanded child inside the safe area.
    ///
    /// It uses per-edge `2 * distance / extent` factors, with the
    /// smallest winning, clamped into `1.02..=1.15`.
    ///
    /// Degenerate geometry (no layout yet) falls back to
    /// [`CUPERTINO_CONTEXT_MENU_OPEN_SCALE`].
    #[must_use]
    pub fn open_scale_for(
        child_center: Vec2,
        child_size: Vec2,
        screen_size: Vec2,
        padding: SafeAreaInsets,
    ) -> f32 {
        let values = [child_center, child_size, screen_size];
        if !values
            .iter()
            .all(|value| value.x.is_finite() && value.y.is_finite())
            || child_size.x <= 0.0
            || child_size.y <= 0.0
            || screen_size.x <= 0.0
            || screen_size.y <= 0.0
        {
            return CUPERTINO_CONTEXT_MENU_OPEN_SCALE;
        }
        let left_max = 2.0 * (child_center.x - padding.left) / child_size.x;
        let top_max = 2.0 * (child_center.y - padding.top) / child_size.y;
        let right_max = 2.0 * (screen_size.x - padding.right - child_center.x) / child_size.x;
        let bottom_max = 2.0 * (screen_size.y - padding.bottom - child_center.y) / child_size.y;
        let min_factor = left_max.min(right_max).min(top_max).min(bottom_max);
        if min_factor.is_finite() {
            min_factor.clamp(
                CUPERTINO_CONTEXT_MENU_MIN_OPEN_SCALE,
                CUPERTINO_CONTEXT_MENU_OPEN_SCALE,
            )
        } else {
            CUPERTINO_CONTEXT_MENU_OPEN_SCALE
        }
    }

    /// Scale of the action sheet: tween `0.0..1.0` chained with
    /// `easeOutBack` on open and `easeInBack` on close.
    #[must_use]
    pub fn sheet_scale(&self) -> f32 {
        let popup = self.popup_progress();
        if popup <= 0.0 {
            return 0.0;
        }
        if self.closing {
            ease_in_back(popup)
        } else {
            ease_out_back(popup)
        }
    }

    /// Opacity of the action sheet (linear with the popup phase, like
    /// Flutter's route animation).
    #[must_use]
    pub fn sheet_opacity(&self) -> f32 {
        self.popup_progress()
    }

    /// Starts (or resumes) opening along the timeline.
    pub const fn begin_open(&mut self) {
        self.closing = false;
        if self.timeline <= 0.0 {
            // Arm the timeline: `advance` only moves a mounted menu, and a
            // zero timeline is the idle-closed state.
            self.timeline = f32::EPSILON;
        }
    }

    /// Starts the reverse close animation.
    ///
    /// The portal stays mounted until the timeline reaches zero.
    ///
    /// From the menu or open phase (`timeline >= PREVIEW_SECS`), only
    /// the popup segment reverses. [`Self::advance`] runs the timeline
    /// back down to `PREVIEW_SECS` over at most
    /// [`CUPERTINO_CONTEXT_MENU_POPUP_SECS`] (335 ms), then jumps
    /// straight to closed.
    ///
    /// In that reverse, the sheet is shaped by `easeInBack` and the
    /// preview shrinks concurrently. This matches Flutter's route
    /// pop (`cupertino/context_menu.dart:786-799,816,995-1003`),
    /// whose decoy and `_openController` were already reset when the
    /// route pushed (`:495-505`).
    ///
    /// A close begun in the preview segment, i.e. an early release
    /// before the route exists, retraces the preview proportionally
    /// instead.
    pub const fn begin_close(&mut self) {
        if self.timeline > 0.0 {
            self.closing = true;
            self.preview_hold = false;
            self.drag = MenuDrag::Idle;
        }
    }

    /// Starts driving the preview scale from a held primary press
    /// (Flutter's `_onTapDown` starts the decoy controller immediately,
    /// before any long-press recognizer accepts).
    pub const fn begin_preview_hold(&mut self) {
        if self.closing || self.timeline >= CUPERTINO_CONTEXT_MENU_TOTAL_SECS {
            return;
        }
        self.preview_hold = true;
        self.closing = false;
        if self.timeline <= 0.0 {
            self.timeline = f32::EPSILON;
        }
    }

    /// Ends a held preview from a tap-up/cancel (Flutter's
    /// `_onTapCompleted`): before the acceptance midpoint the preview
    /// reverses smoothly along the existing close curves, at/after it the
    /// timeline keeps running forward and the menu still opens.
    ///
    /// Returns `true` when the release reversed the preview.
    #[must_use]
    pub const fn end_preview_hold(&mut self) -> bool {
        if !self.preview_hold {
            return false;
        }
        self.preview_hold = false;
        if self.timeline > 0.0
            && self.timeline < CUPERTINO_CONTEXT_MENU_PREVIEW_SECS
            && self.timeline <= CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS
            && !self.closing
        {
            self.closing = true;
            return true;
        }
        false
    }

    /// Resets the per-cycle drag/hold bookkeeping once the timeline has
    /// fully closed (the step system hides the portal at the same point).
    const fn reset_cycle_fields(&mut self) {
        self.preview_hold = false;
        self.portal_shown = false;
        self.drag_offset = Vec2::ZERO;
        self.drag_scale = 1.0;
        self.drag = MenuDrag::Idle;
        self.drag_velocity_y = 0.0;
        self.drag_velocity_smoother.reset();
        self.sheet_drag_factor = 1.0;
        self.sheet_slide_offset = Vec2::ZERO;
        self.sheet_placement_offset = Vec2::ZERO;
        self.open_scale = CUPERTINO_CONTEXT_MENU_OPEN_SCALE;
    }

    /// Child scale for a damped drag translation (Flutter's `_getScale`):
    /// downward (or upward) travel shrinks the child towards
    /// [`CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE`] over `max_drag_distance`
    /// (the screen height).
    #[must_use]
    pub fn drag_scale_for_offset(dy: f32, max_drag_distance: f32) -> f32 {
        if !dy.is_finite() || !max_drag_distance.is_finite() || max_drag_distance <= 0.0 {
            return 1.0;
        }
        let dy_directional = -dy.abs();
        ((max_drag_distance + dy_directional) / max_drag_distance)
            .clamp(CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE, 1.0)
    }

    /// Damped drag translation for a raw cumulative pan distance
    /// (Flutter's `_setDragOffset`): horizontal movement saturates at
    /// ±[`CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP`], upward movement is
    /// damped by [`CUPERTINO_CONTEXT_MENU_DRAG_DAMPING`], downward movement
    /// is undamped.
    #[must_use]
    pub fn damped_drag_offset(distance: Vec2) -> Vec2 {
        if !distance.x.is_finite() || !distance.y.is_finite() {
            return Vec2::ZERO;
        }
        let x = (CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP * distance.x
            / CUPERTINO_CONTEXT_MENU_DRAG_DAMPING)
            .clamp(
                -CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP,
                CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP,
            );
        let y = if distance.y >= 0.0 {
            distance.y
        } else {
            CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP * distance.y
                / CUPERTINO_CONTEXT_MENU_DRAG_DAMPING
        };
        Vec2::new(x, y)
    }

    /// Starts a swipe pan. Only the fully open (static) menu can be
    /// swipe-dragged, like Flutter's `_ContextMenuRouteStatic`. Returns
    /// `true` when the drag was accepted.
    #[must_use]
    pub const fn begin_drag(&mut self) -> bool {
        if !self.is_fully_open() {
            return false;
        }
        self.drag = MenuDrag::Dragging;
        self.drag_offset = Vec2::ZERO;
        self.drag_scale = 1.0;
        self.drag_velocity_y = 0.0;
        self.drag_velocity_smoother.reset();
        true
    }

    /// Folds one velocity `sample` (logical pixels per second, positive
    /// down) into the drag fling estimate through the foundation EMA.
    ///
    /// The smoother is reseeded from [`Self::drag_velocity_y`] when the
    /// pub field was written directly, so external writes stay honoured;
    /// the smoothed result is mirrored back into the pub field.
    pub(super) fn record_drag_velocity(&mut self, sample: f32) {
        if self
            .drag_velocity_smoother
            .value
            .total_cmp(&self.drag_velocity_y)
            != std::cmp::Ordering::Equal
        {
            self.drag_velocity_smoother =
                bevy_ui_foundation::numeric::VelocitySmoother::with_value(self.drag_velocity_y);
        }
        self.drag_velocity_y = self.drag_velocity_smoother.record(sample);
    }

    /// Folds one pan update (cumulative distance from the drag start) into
    /// the damped translation and child scale. Returns `true` when a drag
    /// is in progress.
    #[must_use]
    pub fn drag_update(&mut self, distance: Vec2, max_drag_distance: f32) -> bool {
        if !self.drag.is_dragging() {
            return false;
        }
        if max_drag_distance.is_finite() && max_drag_distance > 0.0 {
            self.drag_max_distance = max_drag_distance;
        }
        self.drag_offset = Self::damped_drag_offset(distance);
        self.drag_scale = Self::drag_scale_for_offset(self.drag_offset.y, self.drag_max_distance);
        true
    }

    /// Starts the spring-back home after a non-dismissing release.
    fn start_drag_return(&mut self) {
        if self.drag_offset == Vec2::ZERO {
            self.drag = MenuDrag::Idle;
            self.drag_scale = 1.0;
        } else {
            self.drag = MenuDrag::Returning {
                from: self.drag_offset,
                elapsed: 0.0,
            };
        }
    }

    /// Ends a swipe pan, as in Flutter's `_onPanEnd`.
    ///
    /// A fling in either direction past
    /// [`CUPERTINO_CONTEXT_MENU_MIN_FLING_VELOCITY_DP_S`] first plays
    /// the 64 ms pre-phase, via [`Self::advance_drag_fling`]:
    ///
    /// * A downward fling moves `+100 dy` further down, then dismisses.
    /// * An upward fling moves back to `dy = 0`, then settles home.
    ///
    /// A non-fling release that shrank the child to
    /// [`CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE`] dismisses along the
    /// existing reverse close timeline.
    ///
    /// Anything else springs back home.
    ///
    /// Returns `true` when the menu is, or after the pre-phase will
    /// be, dismissing.
    #[must_use]
    pub fn drag_end(&mut self, velocity_y: f32) -> bool {
        if !self.drag.is_dragging() {
            return false;
        }
        let velocity_y = finite_or(velocity_y, 0.0);
        if velocity_y.abs() >= CUPERTINO_CONTEXT_MENU_MIN_FLING_VELOCITY_DP_S {
            let away = velocity_y > 0.0;
            let target_y = if away {
                self.drag_offset.y + CUPERTINO_CONTEXT_MENU_FLING_EXTRA_DY_DP
            } else {
                0.0
            };
            self.drag = MenuDrag::Flinging {
                from: self.drag_offset,
                target_y,
                elapsed: 0.0,
                dismiss: away,
            };
            return away;
        }
        self.drag = MenuDrag::Idle;
        if self.drag_scale <= CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE {
            self.begin_close();
            return true;
        }
        self.start_drag_return();
        false
    }

    /// Advances the fling pre-phase by `delta_secs`.
    ///
    /// This is the 64 ms linear pre-phase from Flutter: the move
    /// controller tweens from the release offset to `dy + 100` or
    /// back to `0` (`cupertino/context_menu.dart:1116-1140`).
    ///
    /// On completion, a downward fling continues into the reverse
    /// close. An upward fling settles home, with zero offset and
    /// full scale.
    ///
    /// Returns `true` while the drag translation changed.
    #[must_use]
    pub fn advance_drag_fling(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        let MenuDrag::Flinging {
            from,
            target_y,
            elapsed,
            dismiss,
        } = self.drag
        else {
            return false;
        };
        let finish_now = reduced_motion || !delta_secs.is_finite();
        if !finish_now && delta_secs <= 0.0 {
            return false;
        }
        let elapsed = if finish_now {
            CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS
        } else {
            (elapsed + delta_secs).min(CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS)
        };
        let t = (elapsed / CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS).clamp(0.0, 1.0);
        self.drag_offset = Vec2::new(
            from.x.mul_add(-t, from.x),
            (target_y - from.y).mul_add(t, from.y),
        );
        self.drag_scale = Self::drag_scale_for_offset(self.drag_offset.y, self.drag_max_distance);
        if t >= 1.0 {
            if dismiss {
                self.begin_close();
            } else {
                self.drag_offset = Vec2::ZERO;
                self.drag_scale = 1.0;
                self.drag = MenuDrag::Idle;
            }
        } else {
            self.drag = MenuDrag::Flinging {
                from,
                target_y,
                elapsed,
                dismiss,
            };
        }
        true
    }

    /// Advances the spring-back home by `delta_secs` (600 ms elastic-in in
    /// Flutter). Returns `true` while the drag translation changed.
    #[must_use]
    pub fn advance_drag_return(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        let MenuDrag::Returning { from, elapsed } = self.drag else {
            return false;
        };
        if reduced_motion || !delta_secs.is_finite() {
            self.drag_offset = Vec2::ZERO;
            self.drag_scale = 1.0;
            self.drag = MenuDrag::Idle;
            return true;
        }
        if delta_secs <= 0.0 {
            return false;
        }
        let elapsed = (elapsed + delta_secs).min(CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS);
        let t = (elapsed / CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS).clamp(0.0, 1.0);
        if t >= 1.0 {
            self.drag_offset = Vec2::ZERO;
            self.drag_scale = 1.0;
            self.drag = MenuDrag::Idle;
        } else {
            self.drag_offset = from * ease_in_elastic(1.0 - t);
            self.drag_scale =
                Self::drag_scale_for_offset(self.drag_offset.y, self.drag_max_distance);
            self.drag = MenuDrag::Returning { from, elapsed };
        }
        true
    }

    /// Advances the sheet fade driven by the drag scale (100 ms out past
    /// the sheet threshold, 300 ms back in). Returns `true` when the sheet
    /// factor changed.
    #[must_use]
    pub fn advance_drag_sheet(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        if self.closing {
            return false;
        }
        let target = if self.drag_scale <= CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD {
            0.0
        } else {
            1.0
        };
        if self.sheet_drag_factor.total_cmp(&target) == std::cmp::Ordering::Equal {
            return false;
        }
        if reduced_motion || !delta_secs.is_finite() {
            self.sheet_drag_factor = target;
            return true;
        }
        if delta_secs <= 0.0 {
            return false;
        }
        let duration = if target < self.sheet_drag_factor {
            CUPERTINO_CONTEXT_MENU_DRAG_SHEET_FADE_SECS
        } else {
            CUPERTINO_CONTEXT_MENU_DRAG_SHEET_RETURN_SECS
        };
        let step = delta_secs / duration;
        self.sheet_drag_factor = if target < self.sheet_drag_factor {
            (self.sheet_drag_factor - step).max(target)
        } else {
            (self.sheet_drag_factor + step).min(target)
        };
        true
    }

    /// Advances the staged timeline by `delta_secs`.
    ///
    /// Under reduced motion the transition snaps straight to its end
    /// (fully open, or fully closed when closing). Returns `true` when the
    /// timeline moved (or snapped).
    #[must_use]
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        if reduced_motion {
            if self.closing {
                let changed = self.timeline > 0.0;
                self.timeline = 0.0;
                self.closing = false;
                self.reset_cycle_fields();
                return changed;
            }
            if self.timeline > 0.0 && self.timeline < CUPERTINO_CONTEXT_MENU_TOTAL_SECS {
                self.timeline = CUPERTINO_CONTEXT_MENU_TOTAL_SECS;
                return true;
            }
            return false;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            // An infinite delta is how the step system signals "no clock":
            // snap to the end of the current direction.
            if delta_secs == f32::INFINITY {
                return self.advance(f32::INFINITY, true);
            }
            return false;
        }
        if self.closing {
            // CUP-02: a close that starts in the popup segment only
            // reverses that segment (down to `PREVIEW_SECS`, at most
            // the 335 ms route reverse), then jumps to closed — the
            // preview child handled by Flutter's route reverse rect
            // tween, not a second 800 ms retrace. A close that starts
            // in the preview segment retraces the preview to zero.
            let from_popup = self.timeline >= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS;
            self.timeline -= delta_secs;
            let finished = if from_popup {
                self.timeline <= CUPERTINO_CONTEXT_MENU_PREVIEW_SECS
            } else {
                self.timeline <= 0.0
            };
            if finished {
                self.timeline = 0.0;
                self.closing = false;
                self.reset_cycle_fields();
            }
            true
        } else if self.timeline > 0.0 && self.timeline < CUPERTINO_CONTEXT_MENU_TOTAL_SECS {
            self.timeline = (self.timeline + delta_secs).min(CUPERTINO_CONTEXT_MENU_TOTAL_SECS);
            true
        } else {
            false
        }
    }
}

/// Back-reference from the portal (the open modal subtree) to its anchor.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextMenuPortalOwner {
    /// The context-menu anchor entity owning the transition state.
    pub anchor: Entity,
}

/// Back-reference from an action row to the portal it belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ContextMenuActionOwner {
    /// The [`crate::foundation::OverlayPortal`] that owns the action sheet.
    pub(super) portal: Entity,
    /// The context-menu anchor entity owning the transition state.
    pub(super) anchor: Entity,
}

/// Spawns one action row (gesture surface, label, optional trailing icon).
pub(super) fn spawn_context_menu_action(
    commands: &mut Commands,
    sheet: Entity,
    portal: Entity,
    anchor: Entity,
    action: &CupertinoContextMenuAction,
    theme: &CupertinoThemeData,
    first: bool,
) -> Entity {
    let mut detector = GestureDetector::new().opaque();
    {
        let style = detector.style_mut();
        style.min_height = Val::Px(CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP);
        style.padding = UiRect::new(Val::Px(15.5), Val::Px(17.5), Val::Px(8.0), Val::Px(8.0));
        style.align_items = AlignItems::Center;
        style.justify_content = JustifyContent::SpaceBetween;
        if !first {
            style.border = UiRect::top(Val::Px(0.4));
        }
    }
    let row = detector.spawn_into(commands, Some(sheet));

    let color = action.text_color();
    // Explicit text content is the accessible name when present
    // (it replaces the label); other content keeps the label.
    let semantic_label = action
        .content
        .as_ref()
        .and_then(CupertinoWidgetContent::semantic_label)
        .unwrap_or(&action.label);
    let mut row_entity = commands.entity(row);
    row_entity.insert((
        action.clone(),
        ContextMenuActionOwner { portal, anchor },
        button_semantics(Some(semantic_label), action.disabled),
        CupertinoBgColor(CUPERTINO_CONTEXT_MENU_BACKGROUND),
        BackgroundColor(Color::NONE),
    ));
    if !first {
        row_entity.insert(CupertinoBorderColor(CUPERTINO_CONTEXT_MENU_SEPARATOR));
    }
    if action.disabled {
        row_entity.insert(InteractionDisabled);
    } else {
        row_entity.insert(TabIndex(0));
    }
    row_entity.observe(on_context_menu_action_activated);
    if !action.disabled {
        // Pressed fill observers (Flutter paints the pressed row
        // colour between tap-down and tap-up/cancel).
        row_entity
            .observe(on_context_menu_action_tap_down)
            .observe(on_context_menu_action_tap_up)
            .observe(on_context_menu_action_tap_cancelled);
    }

    let font_size = theme.scaled_font_size(16.0);
    if let Some(content) = &action.content {
        // CUP-23: arbitrary row child (Flutter's `child: Widget`,
        // `cupertino/context_menu_action.dart:27-28`) in place of the
        // label text. Text/icon variants take the 16 pt action style
        // (weight per `isDefaultAction`); entity/element/image spawn
        // verbatim and, as host-owned subtrees, carry no live-scale
        // marker. The adapter spawns sit in Flutter's
        // `Flexible(child:)` slot (`context_menu_action.dart:128`), so
        // their node takes the legacy label's `flex_shrink: 1.0`; the
        // adapter-spawned `Text` variant additionally binds the 16 pt
        // action style and carries the legacy label's live-scale
        // marker (CUP-22).
        let spawned = content.spawn_into(
            commands,
            row,
            theme,
            font_size,
            FontWeight(action.font_weight()),
            0.0,
            color,
        );
        tag_spawned_action_content(commands, spawned, content, anchor);
    } else {
        commands
            .spawn((
                Text::new(action.label.clone()),
                TextFont {
                    font_size: FontSize::Px(font_size),
                    weight: FontWeight(action.font_weight()),
                    ..TextFont::default()
                },
                Node {
                    flex_shrink: 1.0,
                    ..Node::default()
                },
                Pickable::IGNORE,
                ChildOf(row),
                // CUP-22: live Dynamic-Type target resolved at the anchor.
                CupertinoContextMenuScaledText {
                    anchor,
                    kind: CupertinoContextMenuTextKind::ActionLabel,
                },
            ))
            .insert((CupertinoTextColor(color), TextColor(Color::NONE)));
    }

    if let Some(icon) = action.trailing_icon {
        commands
            .spawn((
                Text::new(icon.glyph()),
                CupertinoIconGlyph(icon),
                TextFont {
                    font_size: FontSize::Px(21.0),
                    ..TextFont::default()
                },
                Node::default(),
                Pickable::IGNORE,
                ChildOf(row),
                // CUP-22: live Dynamic-Type target resolved at the anchor.
                CupertinoContextMenuScaledText {
                    anchor,
                    kind: CupertinoContextMenuTextKind::ActionIcon,
                },
            ))
            .insert((CupertinoIconColor(color), TextColor(Color::NONE)));
    }

    row
}

/// Tags adapter-spawned action content (CUP-23).
///
/// The `Text`, `Icon`, and `NamedIcon` roots spawned by
/// [`CupertinoWidgetContent::spawn_into`] take the Flutter
/// `Flexible(child:)` shrink (`flex_shrink: 1.0`, like the legacy
/// label).
///
/// The style-bound `Text` root additionally carries the 16 pt
/// action label's live-scale marker (CUP-22). Host-owned image,
/// entity, and element subtrees stay untouched.
fn tag_spawned_action_content(
    commands: &mut Commands,
    spawned: Entity,
    content: &CupertinoWidgetContent,
    anchor: Entity,
) {
    match content {
        CupertinoWidgetContent::Text(_) => {
            commands.entity(spawned).insert((
                Node {
                    flex_shrink: 1.0,
                    ..Node::default()
                },
                CupertinoContextMenuScaledText {
                    anchor,
                    kind: CupertinoContextMenuTextKind::ActionLabel,
                },
            ));
        }
        CupertinoWidgetContent::Icon(_) | CupertinoWidgetContent::NamedIcon(_) => {
            commands.entity(spawned).insert(Node {
                flex_shrink: 1.0,
                ..Node::default()
            });
        }
        CupertinoWidgetContent::Image(_)
        | CupertinoWidgetContent::Entity(_)
        | CupertinoWidgetContent::Element(_) => {}
    }
}

//! Time-driven transitions of the text field and search view.

use bevy::ecs::component::Component;

use crate::foundations::motion::EasingToken;
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::numeric::interval_progress;

use super::{Md3SearchState, Md3TextFieldState};

/// Time-driven open/close transition of an `Md3SearchViewPanel`.
///
/// Flutter pushes the `SearchView` as a route whose `transitionDuration`
/// is `_kOpenViewDuration` = 600 ms (`search_anchor.dart:38-39`).
///
/// The rect tween uses `Curves.easeInOutCubicEmphasized` and the content
/// fades on staggered intervals: the surface over the first half, the
/// divider over the first sixth, the icons over the second sixth, and the
/// result list from `133/600` to `233/600`
/// (`search_anchor.dart:40-48`).
///
/// Full-screen panels keep viewport size and ride the tweened
/// rect's top-left (Flutter's route layout); docked panels translate
/// out of the bar. The surface and the list fade with the same
/// intervals either way.
///
/// `animate_search_view_system` advances the component from `Time`;
/// clicking a result or pressing `Escape` starts the reverse transition
/// before the panel is despawned. Reduced Motion resolves the transition
/// immediately.
///
/// The closing transition samples every interval through its flipped
/// `reverseCurve` (`search_anchor.dart` wraps each `Interval` in
/// `FlippedCurve` for the pop): at controller progress `p` a closing
/// element reads `1 - interval(1 - p)`, so the elements that faded in
/// first disappear first.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SearchViewMotion {
    /// Linear progress from closed (`0.0`) to fully open (`1.0`).
    progress: f32,
    /// Whether the panel is playing its close transition.
    closing: bool,
}

impl Md3SearchViewMotion {
    /// Creates the transition for a freshly opened panel.
    pub(super) const fn opening() -> Self {
        Self {
            progress: 0.0,
            closing: false,
        }
    }

    /// Creates the transition for a panel that was rebuilt while already open.
    ///
    /// Flutter rebuilds the view content without replaying the route push, so a
    /// state-driven rebuild must not restart the opening transition.
    pub(super) const fn settled() -> Self {
        Self {
            progress: 1.0,
            closing: false,
        }
    }

    /// Returns the linear transition progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.progress
    }

    /// Returns `true` while the panel plays its close transition.
    #[must_use]
    pub const fn is_closing(&self) -> bool {
        self.closing
    }

    /// Starts the close transition from the current progress.
    pub(super) const fn begin_close(&mut self) {
        self.closing = true;
    }

    /// Reverses a running close transition when the view is reopened.
    pub(super) const fn reopen(&mut self) {
        self.closing = false;
    }

    /// Samples one fade interval for the current direction.
    ///
    /// The content intervals (divider, icons, list) parent the
    /// route's *curved* animation in Flutter (`_ViewContent`
    /// receives `curvedAnimation`, `search_anchor.dart:947,1108-1122`),
    /// so they sample the eased rect progress in both directions:
    /// forward directly, closing through the flipped
    /// `reverseCurve`. That puts the header icons at full interval
    /// value well before mid-open (the eased progress crosses the
    /// icons interval by ~100 ms) and clears them within the first
    /// part of the pop. The surface curve parents the raw route
    /// animation (`search_anchor.dart:924-928`) and keeps the raw
    /// reading in both directions.
    fn interval_opacity(self, start: f32, end: f32, on_curved_animation: bool) -> f32 {
        if self.closing {
            let elapsed = if on_curved_animation {
                EasingToken::EmphasizedCubic.sample(1.0 - self.progress)
            } else {
                1.0 - self.progress
            };
            1.0 - interval_progress(elapsed, start, end)
        } else if on_curved_animation {
            interval_progress(self.rect_progress(), start, end)
        } else {
            interval_progress(self.progress, start, end)
        }
    }

    /// Opacity of the view surface (`_kViewFadeOnInterval`, first half).
    #[must_use]
    pub fn view_opacity(&self) -> f32 {
        self.interval_opacity(0.0, 0.5, false)
    }

    /// Opacity of the divider and group headings
    /// (`_kViewDividerFadeOnInterval`, first sixth).
    #[must_use]
    pub fn divider_opacity(&self) -> f32 {
        self.interval_opacity(0.0, 1.0 / 6.0, true)
    }

    /// Opacity of the leading/trailing icons
    /// (`_kViewIconsFadeOnInterval`, the second sixth).
    #[must_use]
    pub fn icons_opacity(&self) -> f32 {
        self.interval_opacity(1.0 / 6.0, 2.0 / 6.0, true)
    }

    /// Opacity of the suggestion/result list
    /// (`_kViewListFadeOnInterval`, `133/600 ..= 233/600`).
    #[must_use]
    pub fn list_opacity(&self) -> f32 {
        self.interval_opacity(133.0 / 600.0, 233.0 / 600.0, true)
    }

    /// Eased progress of the growing rect
    /// (`Curves.easeInOutCubicEmphasized`), flipped while closing.
    #[must_use]
    pub fn rect_progress(&self) -> f32 {
        if self.closing {
            1.0 - EasingToken::EmphasizedCubic.sample(1.0 - self.progress)
        } else {
            EasingToken::EmphasizedCubic.sample(self.progress)
        }
    }

    /// Advances the transition by `delta_secs` and reports whether it finished.
    ///
    /// A closing transition finishes at `0.0`, an opening one at `1.0`. Under
    /// Reduced Motion the target is reached in one step.
    pub(super) fn advance(
        &mut self,
        delta_secs: f32,
        duration_secs: f32,
        reduced_motion: bool,
    ) -> bool {
        let target = if self.closing { 0.0 } else { 1.0 };
        let step = if reduced_motion || duration_secs <= 0.0 {
            1.0
        } else {
            (delta_secs / duration_secs).clamp(0.0, 1.0)
        };
        if self.progress < target {
            self.progress = (self.progress + step).min(target);
        } else if self.progress > target {
            self.progress = (self.progress - step).max(target);
        }
        (self.progress - target).abs() <= f32::EPSILON
    }
}

/// Fade transition of the collapsed `Md3Search` anchor bar.
///
/// Flutter fades the anchor (the `SearchBar`) out over 150 ms as the view
/// route opens and back in as it closes, through an `AnimatedOpacity`
/// (`search_anchor.dart:43,682-686`) whose implicit curve is linear.
///
/// `animate_search_anchor_system` advances the component from `Time` and
/// applies [`Self::opacity`] to the bar container's `ThemeColorAlpha`.
///
/// A statically spawned expanded search is settled builder state (the
/// panel likewise spawns settled), so its bar stays visible until the
/// expansion state first changes at runtime; Reduced Motion resolves the
/// fade immediately.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SearchAnchorMotion {
    /// Linear controller progress from bar visible (`0.0`) to faded (`1.0`).
    progress: f32,
    /// Expansion state observed on the previous frame.
    was_expanded: bool,
    /// Whether the field was spawned expanded and has not toggled since.
    settled_static: bool,
}

impl Md3SearchAnchorMotion {
    /// Creates the anchor fade for a freshly spawned search bar.
    pub(super) const fn spawned(state: &Md3SearchState) -> Self {
        Self {
            progress: 0.0,
            was_expanded: state.expanded,
            settled_static: state.expanded,
        }
    }

    /// Returns the linear fade progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.progress
    }

    /// Returns the bar opacity: `1.0` visible, `0.0` fully faded out.
    ///
    /// Flutter drives the anchor fade with an `AnimatedOpacity`
    /// (`search_anchor.dart:682-686`), whose implicit curve defaults
    /// to linear, so the opacity reads the controller directly in
    /// both directions.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        1.0 - self.progress.clamp(0.0, 1.0)
    }

    /// Whether [`Self::advance`] would leave every field unchanged
    /// for `expanded`, so callers can skip the mutable borrow on
    /// idle frames (a no-op advance must not mark the component).
    #[must_use]
    pub(super) const fn advance_is_noop(self, expanded: bool) -> bool {
        let target: f32 = if expanded { 1.0 } else { 0.0 };
        expanded == self.was_expanded
            && (self.settled_static || self.progress.to_bits() == target.to_bits())
    }

    /// Advances the fade towards the expansion target by `delta_secs`.
    pub(super) fn advance(&mut self, expanded: bool, delta_secs: f32, reduced_motion: bool) {
        if self.settled_static && expanded == self.was_expanded {
            return;
        }
        self.settled_static = false;
        let target = if expanded { 1.0 } else { 0.0 };
        self.was_expanded = expanded;
        if reduced_motion {
            self.progress = target;
            return;
        }
        let step = (delta_secs / SEARCH_ANCHOR_FADE_SECS).clamp(0.0, 1.0);
        self.progress = approach(self.progress, target, step);
    }
}

/// Duration of Flutter's search-anchor fade (150 ms, `search_anchor.dart`).
const SEARCH_ANCHOR_FADE_SECS: f32 = 0.150;

/// Samples a `CurvedAnimation` value for controller progress `controller`.
///
/// Forward playback applies the curve directly; reverse playback applies the
/// flipped curve, `1 - curve(1 - p)`, which is Flutter's
/// `FlippedCurve(fastOutSlowIn)` reverse-curve semantics.
fn curved_progress(controller: f32, reverse: bool) -> f32 {
    let controller = controller.clamp(0.0, 1.0);
    if reverse {
        EasingCurve::FastOutSlowIn
            .try_flipped()
            .unwrap_or(EasingCurve::FastOutSlowIn)
            .ease(controller)
    } else {
        EasingCurve::FastOutSlowIn.ease(controller)
    }
}

/// Flutter's `_kTransitionDuration` for the floating-label transition
/// (167 ms, `input_decorator.dart:40`). There is no M3 duration token at
/// 167 ms, so the Flutter duration is used verbatim instead of snapping to
/// `Short3` (150 ms).
pub(super) const LABEL_TRANSITION_SECS: f32 = 0.167;

/// Flutter's `_kHintFadeTransitionDuration` (20 ms, `input_decorator.dart:63`).
const HINT_FADE_SECS: f32 = 0.020;

/// Peak horizontal amplitude of the error shake in device-independent pixels.
const SHAKE_AMPLITUDE_DP: f32 = 4.0;

/// Number of full shake oscillations over the 167 ms error transition.
const SHAKE_OSCILLATIONS: f32 = 1.5;

/// Time-driven transition state of an `Md3TextField` visual shell.
///
/// Flutter's `InputDecorator` animates the floating label over
/// `_kTransitionDuration = 167 ms` (`input_decorator.dart:40`) through a
/// `CurvedAnimation` with the `fastOutSlowIn` curve forward and its
/// flipped curve in reverse.
///
/// The label scales from `1.0` to `_kFinalLabelScale` (`0.75`,
/// `input_decorator.dart:42`), translates from its inline position
/// (`labelShouldWithdraw == false`, i.e. blurred and empty) to the
/// container edge, and cross-fades between its unfocused and focused
/// colours.
///
/// The inline hint fades independently over
/// `_kHintFadeTransitionDuration = 20 ms` (`input_decorator.dart:63`,
/// `AnimatedOpacity` on `fastOutSlowIn`), driven by its own small
/// controller rather than a scaled copy of the label progress.
///
/// When an error message appears or changes, the shaking-label
/// controller (`_shakingLabelController`, `input_decorator.dart:2029`)
/// plays a 167 ms horizontal shake of the floating label. The character
/// counter has no animation in Flutter (only an
/// `AnimatedDefaultTextStyle` restyle on style changes), so it never
/// pulses.
///
/// The border indicator animates on the same controller. Flutter's
/// `_BorderContainer` (`input_decorator.dart:222-228, 247-251`) owns a
/// second 167 ms `AnimationController` on the identical `fastOutSlowIn`
/// curve (flipped in reverse) and lerps the resolved border side
/// (`BorderSide` width and colour, `input_border.dart:214-232`)
/// whenever the focused border resolves differently.
///
/// This shell reuses the focus controller progress above instead of a
/// second timer: [`Self::eased_focus_progress`] drives both border width
/// (`1.0` unfocused to `2.0` focused, `input_decorator.dart:5972, 5980`)
/// and border colour (unfocused `outline`/`onSurfaceVariant`, focused
/// `primary`; `error` while in the error state).
///
/// `sync_text_field_visuals_system` still paints the target token/width
/// in the focus frame (the fallback for shells without motion state);
/// `animate_text_field_visuals_system` overwrites them with the lerped
/// values in the same frame and on every frame until the controller
/// settles.
///
/// `animate_text_field_visuals_system` advances the component from the
/// `Time` delta. Under `Md3Theme::reduced_motion` every transition resolves
/// immediately in its end state (and the shake is suppressed).
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3TextFieldMotion {
    /// Linear controller progress from unfocused (`0.0`) to focused (`1.0`).
    pub(super) focus_progress: f32,
    /// Linear controller progress of the floating label from inline (`0.0`)
    /// to floated (`1.0`); sampled through the direction-aware curve by
    /// [`Self::label_progress`].
    pub(super) label_float: f32,
    /// Linear progress of the independent 20 ms hint fade in `0.0..=1.0`.
    pub(super) hint_progress: f32,
    /// Whether the focus controller is travelling back towards unfocused.
    pub(super) focus_reverse: bool,
    /// Whether the label controller is travelling back inline.
    pub(super) label_reverse: bool,
    /// Whether the hint controller is travelling back to hidden.
    pub(super) hint_reverse: bool,
    /// Linear hover progress of the filled-container tint in `0.0..=1.0`.
    pub(super) hover_progress: f32,
    /// Hover resolved by `sync_text_field_visuals_system` for the current
    /// frame, including hovered descendants (the value text is usually the
    /// picked entity under the pointer).
    pub(super) hovered: bool,
    /// Elapsed fraction of the 167 ms error shake in `0.0..=1.0`; `1.0` when
    /// idle or finished.
    pub(super) shake_progress: f32,
    /// Whether the error shake is currently playing.
    pub(super) shake_active: bool,
    /// Error text observed on the previous frame (`None` when empty).
    pub(super) error_snapshot: Option<String>,
    /// Border endpoint tween state (WP-4/T11): when the resolved
    /// border endpoints change while the focus factor is settled, the
    /// rendered colour tweens from the previous colour over 167 ms
    /// instead of snapping.
    pub(super) border_rendered: bevy::color::Color,
    pub(super) border_tween_from: bevy::color::Color,
    pub(super) border_tween_to: bevy::color::Color,
    pub(super) border_tween_progress: f32,
    pub(super) border_prev_unfocused: bevy::color::Color,
    pub(super) border_prev_focused: bevy::color::Color,
    pub(super) border_initialized: bool,
    /// Inline-label travel offset captured at spawn (see
    /// [`inline_label_offset_dp`]).
    pub(super) inline_label_offset_dp: f32,
}

impl Md3TextFieldMotion {
    /// Creates the motion state for a freshly spawned field.
    pub(super) fn spawned(state: &Md3TextFieldState) -> Self {
        Self {
            focus_progress: if state.focused { 1.0 } else { 0.0 },
            label_float: if label_is_floating(state) { 1.0 } else { 0.0 },
            hint_progress: hint_target(state),
            focus_reverse: false,
            label_reverse: false,
            hint_reverse: false,
            hover_progress: 0.0,
            hovered: false,
            shake_progress: 1.0,
            shake_active: false,
            error_snapshot: (!state.error_text.is_empty()).then(|| state.error_text.clone()),
            border_rendered: bevy::color::Color::WHITE,
            border_tween_from: bevy::color::Color::WHITE,
            border_tween_to: bevy::color::Color::WHITE,
            border_tween_progress: 1.0,
            border_prev_unfocused: bevy::color::Color::WHITE,
            border_prev_focused: bevy::color::Color::WHITE,
            border_initialized: false,
            inline_label_offset_dp: inline_label_offset_dp(state),
        }
    }

    /// Returns the linear focus controller progress in `0.0..=1.0`.
    #[must_use]
    pub const fn focus_progress(&self) -> f32 {
        self.focus_progress
    }

    /// Returns the eased focus progress used for the label and border mixes.
    ///
    /// Forward playback is `fastOutSlowIn(p)`; reverse playback is the
    /// flipped curve `1 - fastOutSlowIn(1 - p)`.
    #[must_use]
    pub fn eased_focus_progress(&self) -> f32 {
        curved_progress(self.focus_progress, self.focus_reverse)
    }

    /// Returns the linear floating-label controller progress in `0.0..=1.0`.
    ///
    /// Flutter floats the label as soon as the field is focused or non-empty
    /// (`_RenderDecoration.labelShouldWithdraw`, `input_decorator.dart:1040`).
    /// Use [`Self::label_progress`] for the eased visual travel.
    #[must_use]
    pub const fn label_float(&self) -> f32 {
        self.label_float
    }

    /// Returns the eased floating-label progress in `0.0..=1.0`.
    ///
    /// At half the 167 ms controller travel the label is already about
    /// `fastOutSlowIn(0.5) ≈ 0.775` of the way to its floated position.
    #[must_use]
    pub fn label_progress(&self) -> f32 {
        curved_progress(self.label_float, self.label_reverse)
    }

    /// Returns the linear hint-fade controller progress in `0.0..=1.0`.
    #[must_use]
    pub const fn hint_progress(&self) -> f32 {
        self.hint_progress
    }

    /// Returns the eased hint opacity factor in `0.0..=1.0`.
    #[must_use]
    pub fn hint_eased_progress(&self) -> f32 {
        curved_progress(self.hint_progress, self.hint_reverse)
    }

    /// Returns the current filled-container hover tint progress in
    /// `0.0..=1.0`.
    #[must_use]
    pub const fn hover_progress(&self) -> f32 {
        self.hover_progress
    }

    /// Returns `true` while the 167 ms error shake is playing.
    #[must_use]
    pub const fn is_shaking(&self) -> bool {
        self.shake_active
    }

    /// Returns the elapsed fraction of the error shake in `0.0..=1.0`.
    #[must_use]
    pub const fn shake_progress(&self) -> f32 {
        self.shake_progress
    }

    /// Returns the horizontal shake offset of the floating label in dp.
    ///
    /// The offset oscillates sinusoidally with a decaying envelope and is
    /// exactly zero at both ends of the 167 ms transition.
    #[must_use]
    pub fn shake_offset_dp(&self) -> f32 {
        if self.shake_active {
            shake_offset(self.shake_progress)
        } else {
            0.0
        }
    }

    /// Advances the transitions by `delta_secs`.
    ///
    /// A non-empty error text that differs from the previous frame starts
    /// (or restarts) the 167 ms shake. Under Reduced Motion every transition
    /// jumps to its end state regardless of the elapsed time and the shake
    /// is suppressed.
    pub(super) fn advance(
        &mut self,
        focus_target: f32,
        float_target: f32,
        hint_target: f32,
        hover_target: f32,
        error_text: Option<&str>,
        delta_secs: f32,
        duration_secs: f32,
        reduced_motion: bool,
    ) {
        let error_owned = error_text.filter(|text| !text.is_empty());
        if error_owned != self.error_snapshot.as_deref() {
            self.error_snapshot = error_owned.map(str::to_owned);
            // WP-4/T11: Flutter only shakes once the label controller
            // has settled (`input_decorator.dart:2093-2100`).
            if error_owned.is_some()
                && !reduced_motion
                && (self.label_float - float_target).abs() < f32::EPSILON
            {
                self.shake_progress = 0.0;
                self.shake_active = true;
            }
        }
        update_direction(&mut self.focus_reverse, self.focus_progress, focus_target);
        update_direction(&mut self.label_reverse, self.label_float, float_target);
        update_direction(&mut self.hint_reverse, self.hint_progress, hint_target);
        if reduced_motion {
            self.focus_progress = focus_target;
            self.label_float = float_target;
            self.hint_progress = hint_target;
            self.hover_progress = hover_target;
            self.shake_active = false;
            self.shake_progress = 1.0;
            return;
        }
        let step = if duration_secs > 0.0 {
            (delta_secs / duration_secs).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Flutter's hover tint uses its own 15 ms linear controller
        // (`_kHoverDuration`, `input_decorator.dart:205`).
        let hover_step = (delta_secs / HOVER_DURATION_SECS).clamp(0.0, 1.0);
        let hint_step = (delta_secs / HINT_FADE_SECS).clamp(0.0, 1.0);
        self.focus_progress = approach(self.focus_progress, focus_target, step);
        self.label_float = approach(self.label_float, float_target, step);
        self.hint_progress = approach(self.hint_progress, hint_target, hint_step);
        self.hover_progress = approach(self.hover_progress, hover_target, hover_step);
        if self.shake_active {
            self.shake_progress =
                (self.shake_progress + delta_secs / LABEL_TRANSITION_SECS).min(1.0);
            if self.shake_progress >= 1.0 {
                self.shake_active = false;
            }
        }
    }
}

/// Records the travel direction of one curved controller for the next sample.
fn update_direction(reverse: &mut bool, current: f32, target: f32) {
    if target > current {
        *reverse = false;
    } else if target < current {
        *reverse = true;
    }
}

/// Horizontal offset of the shaking label at shake progress `progress`.
///
/// WP-4/T11: piecewise-linear through the same decaying keyframes the
/// sinusoid sampled (Flutter's shaking-label tween is linear between
/// its stops, `input_decorator.dart:2093-2100`): zero at both ends,
/// alternating extremes every `1 / (2 * SHAKE_OSCILLATIONS)` of the
/// run with linearly decaying amplitude.
fn shake_offset(progress: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    if progress >= 1.0 || progress <= 0.0 {
        return 0.0;
    }
    // Keyframe index within the decaying square-wave: extremes at
    // segment midpoints, zero crossings at segment boundaries.
    let segments = SHAKE_OSCILLATIONS * 2.0;
    let scaled = progress * segments;
    let segment = scaled.floor();
    let frac = scaled - segment;
    let sign = if segment % 2.0 < 1.0 { 1.0 } else { -1.0 };
    let amplitude = SHAKE_AMPLITUDE_DP * (1.0 - progress);
    // Triangle wave within the segment: 0 -> sign*amplitude -> 0.
    let triangle = if frac < 0.5 {
        frac * 2.0
    } else {
        (1.0 - frac) * 2.0
    };
    sign * amplitude * triangle
}

/// Duration of Flutter's filled-container hover tint
/// (`_kHoverDuration = 15 ms`, `input_decorator.dart:205`).
const HOVER_DURATION_SECS: f32 = 0.015;

/// Moves `value` towards `target` by at most `step`.
fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {
        (value + step).min(target)
    } else if value > target {
        (value - step).max(target)
    } else {
        target
    }
}

/// Returns `true` when Flutter draws the label above the input instead of inline.
///
/// `_labelShouldWithdraw = !isEmpty || (isFocused && enabled)`
/// (`input_decorator.dart:1964`): a disabled non-empty field still
/// floats its label, while focus alone only withdraws it when enabled
/// (md-inputs WP-4/T17).
///
/// The `floatingLabelBehavior` override (WP-4/T3) still wins: `always`
/// floats even disabled/empty, `never` never floats.
pub(super) const fn label_is_floating(state: &Md3TextFieldState) -> bool {
    match state.floating_label_behavior {
        super::decoration::Md3FloatingLabelBehavior::Always => true,
        super::decoration::Md3FloatingLabelBehavior::Never => false,
        super::decoration::Md3FloatingLabelBehavior::Auto => {
            !state.value.is_empty() || (state.enabled && state.focused)
        }
    }
}

/// Returns the alpha of the inline hint.
///
/// Flutter shows the hint only when the field is empty *and* the label is not
/// drawn inline (`showHint = isEmpty && !_hasInlineLabel`,
/// `input_decorator.dart:2337`). Without a label the hint is always visible for
/// an empty field.
pub(super) fn hint_alpha(state: &Md3TextFieldState, motion: Option<&Md3TextFieldMotion>) -> f32 {
    if !state.value.is_empty() || state.label.is_empty() {
        return 1.0;
    }
    motion.map_or(1.0, Md3TextFieldMotion::hint_eased_progress)
}

/// Returns the target of the independent 20 ms hint fade.
///
/// Flutter fades the hint in over `_kHintFadeTransitionDuration` once the
/// label floats away (`input_decorator.dart:58-63`); the fade has its own
/// controller, so it completes long before the 167 ms label transition.
///
/// Without a label (or with a value, which blanks the hint text itself)
/// the hint target is fully visible.
pub(super) const fn hint_target(state: &Md3TextFieldState) -> f32 {
    if !state.value.is_empty() || state.label.is_empty() || label_is_floating(state) {
        1.0
    } else {
        0.0
    }
}

/// The label's resting scale once floated (`_kFinalLabelScale`).
const FINAL_LABEL_SCALE: f32 = 0.75;

/// Height of the floating-label layout row in device-independent pixels:
/// Flutter's `floatingLabelHeight` (`4 + 0.75 * 16`,
/// `input_decorator.dart:2663`). With the 24 dp input line
/// ([`VALUE_ROW_HEIGHT_DP`]) and the filled content padding the field
/// fits into its 56 dp (`8 + 16 + 24 + 8`).
///
/// This is also the line height of the floating label
/// ([`LABEL_LINE_HEIGHT_FACTOR`]).
pub(super) const LABEL_ROW_HEIGHT_DP: f32 = 16.0;

/// Line height of the label of a filled field, relative to its font size.
///
/// Flutter pins both label styles to `height: 1`
/// (`input_decorator.dart:2236` inline, `:2275` floating), so the label
/// line box is exactly the font size and the floated box is that box
/// scaled by `_kFinalLabelScale` in the paint transform
/// (`input_decorator.dart:1661-1688`). The kit instead animates the
/// font size itself (16 → 12), so a factor of 1 reproduces the same
/// glyph box: with the old `bodyLarge` factor of 1.5 the floated
/// glyphs sat about 2.5 dp too deep (measured against stock Flutter).
pub(super) const LABEL_LINE_HEIGHT_FACTOR: f32 = 1.0;

/// Height (and multiline pitch) of the value/input line in
/// device-independent pixels: `bodyLarge`'s line height
/// (`16 * 1.5 = 24` dp, `typography.dart`). The value text carries the
/// matching `1.5` line-height factor, so its baseline lands where
/// Flutter's paragraph puts it inside the same 24 dp line box
/// (measured against the recorded references).
pub(super) const VALUE_ROW_HEIGHT_DP: f32 = 24.0;

/// Top gap of the supporting-text / counter footer in device-independent
/// pixels.
///
/// Flutter's `subtextGap` is `4` for M3 (`input_decorator.dart:737`):
/// `_computeSubtextSizes` adds it to the larger child baseline
/// (`:943-944`) and `performLayout` places helper/error (and the
/// counter, which merges the helper style, `:2559-2562`) at
/// `subtextBaseline - ownBaseline` (`:1424, 1434-1443`), so with both
/// children in `bodySmall` the footer line box starts exactly 4 dp
/// below the container bottom. The footer row's top margin is that
/// gap — no raster compensation: the `bodySmall` line height below
/// reproduces Flutter's leading distribution, so the glyphs land at
/// the same offset inside the line box (measured parity: error text
/// 87.5 dp from the canvas top on both sides for the stock cases).
pub(super) const FOOTER_TOP_GAP_DP: f32 = 4.0;

/// Line-height factor of `bodySmall` (`height: 1.33`,
/// `typography.dart:2111`); the helper/error styles are `bodySmall`
/// copies (`input_decorator.dart:6085-6097`) and the counter merges
/// the helper style (`:2559-2562`).
pub(super) const BODY_SMALL_LINE_HEIGHT_FACTOR: f32 = 1.33;

/// Height of the supporting-text / counter footer line in device-independent
/// pixels: the `bodySmall` line box at the default 12 sp size
/// (`12 * 1.33`; the footer height is `max(child heights) + subtextGap`
/// in Flutter, `input_decorator.dart:946`).
pub(super) const FOOTER_HEIGHT_DP: f32 = 12.0 * BODY_SMALL_LINE_HEIGHT_FACTOR;

/// Vertical distance between the inline and the floated label position.
///
/// The inline label's line box is 16 dp high (`height: 1`, see
/// [`LABEL_LINE_HEIGHT_FACTOR`]) and centred in the 56 dp field, so it
/// starts 20 dp from the container top (`input_decorator.dart:1446-1449`
/// centre layout). The label node starts below the 8 dp top
/// `contentPadding`, leaving a 12 dp travel offset; floated, the box
/// top is `contentPadding.top` itself (`floatingY`,
/// `input_decorator.dart:1661-1663`), so the offset ends at 0.
pub(super) const INLINE_LABEL_OFFSET_DP: f32 = 12.0;

/// Letter tracking of the floating label in pixels for an animated
/// label font size.
///
/// Flutter's label style is `bodyLarge` (16 sp, weight 400,
/// letter-spacing 0.5 sp, `typography.dart:2109`); the floated label
/// is that laid-out box scaled by `_kFinalLabelScale`
/// (`input_decorator.dart:42, 1620`), so the effective tracking
/// scales with the font: `0.5 * font_size / 16` (0.5 dp inline,
/// 0.375 dp floated at text scale 1).
pub(super) const fn label_letter_spacing(font_size: f32) -> f32 {
    body_large_letter_spacing(font_size)
}

/// Letter tracking of `bodyLarge` text in pixels for a font size:
/// Flutter's `bodyLarge` is 16 sp with letter-spacing 0.5 sp
/// (`typography.dart:2109`), and the input, the hint, and the
/// prefix/suffix affixes all carry that style (`text_field.dart:1892`;
/// `input_decorator.dart:2194-2205, 2420, 2431`), so the tracking
/// scales with the font: `0.5 * font_size / 16`.
pub(super) const fn body_large_letter_spacing(font_size: f32) -> f32 {
    font_size * (0.5 / 16.0)
}

/// Letter tracking of `bodySmall` text in pixels for a font size:
/// Flutter's `bodySmall` is 12 sp with letter-spacing 0.4 sp
/// (`typography.dart:2111`), and the helper/error styles are
/// `bodySmall` copies while the counter merges the helper style
/// (`input_decorator.dart:6085-6097, 2559-2562`), so the tracking
/// scales with the font: `0.4 * font_size / 12`.
pub(super) const fn body_small_letter_spacing(font_size: f32) -> f32 {
    font_size * (0.4 / 12.0)
}

/// Resolves the label font size and vertical offset for `progress`.
pub(super) fn label_visual(progress: f32, font_size: f32, inline_offset_dp: f32) -> (f32, f32) {
    let progress = progress.clamp(0.0, 1.0);
    let scale = (FINAL_LABEL_SCALE - 1.0).mul_add(progress, 1.0);
    let offset = inline_offset_dp * (font_size / 16.0) * (1.0 - progress);
    (font_size * scale, offset)
}

/// Inline-label travel offset for `state`'s visible line count.
///
/// The inline label is vertically centred in the field (Flutter
/// `centerLayout` on the label box): with `L` visible lines the
/// centre sits `12 * L` dp below the floated position (the label
/// line box is half of one 24 dp line pitch, so each added line
/// pushes the centre down by half a pitch). Spawn-time snapshot:
/// typing past the current lines while floated does not move the
/// inline position (the label only reruns this travel on blur).
pub(super) fn inline_label_offset_dp(state: &Md3TextFieldState) -> f32 {
    INLINE_LABEL_OFFSET_DP * crate::usize_to_f32(state.visible_line_count())
}

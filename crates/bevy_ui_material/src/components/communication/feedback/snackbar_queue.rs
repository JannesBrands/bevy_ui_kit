//! Snackbar queue and transition state.

use std::collections::VecDeque;

use bevy::color::Color;
use bevy::ecs::change_detection::{DetectChanges as _, DetectChangesMut as _};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::prelude::{EntityEvent, Visibility};
use bevy::time::Time;
use bevy::ui::{ComputedNode, Node, PositionType, UiTransform, Val};
use bevy_ui_foundation::{EasingCurve, TimedCurve, UiOpacity};

use crate::core::layout::Md3EdgeInsets;
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::motion::sample_cubic;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, srgb_matched_color};
use crate::foundations::theme::Md3Theme;

use super::snackbar::{
    FAST_OUT_SLOW_IN_CURVE, Md3Snackbar, Md3SnackbarAction, Md3SnackbarBehavior,
    Md3SnackbarDismissDirection, SNACKBAR_FADE_IN_CURVE, SNACKBAR_HEIGHT_CURVE,
    SNACKBAR_TRANSITION_DURATION_SECS, fast_out_slow_in, interval_cubic, threshold_zero,
};
use bevy_ui_foundation::numeric::fraction_or;

/// Single-parent enter/exit clock over a foundation [`TimedCurve`].
///
/// The shared core of the banner and snackbar transitions: one parent
/// value in `0.0..=1.0` travels to `1.0` on entry and back to `0.0` on
/// exit at a fixed rate (proportional durations), so a mid-entrance
/// dismissal stays continuous.
///
/// Consumers keep their historical public mirror fields and write them
/// back from this curve after every step; the curve is the single clock,
/// the mirrors are read-only views for hosts that pose the fields directly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Md3EnterExitCurve {
    curve: TimedCurve,
}

impl Md3EnterExitCurve {
    /// Creates a transition from `from` to `to` over `duration_secs`.
    #[must_use]
    pub fn new(from: f32, to: f32, duration_secs: f32, curve: EasingCurve) -> Self {
        Self {
            curve: TimedCurve::new(from, to, duration_secs, curve),
        }
    }

    /// Creates a settled curve pinned at `value`.
    #[must_use]
    pub fn settled_at(value: f32) -> Self {
        Self {
            curve: TimedCurve::settled_at(value),
        }
    }

    /// Current eased parent value.
    #[must_use]
    pub fn value(&self) -> f32 {
        self.curve.value()
    }

    /// Start value of the current leg.
    #[must_use]
    pub const fn from_value(&self) -> f32 {
        self.curve.from
    }

    /// Target value of the current leg.
    #[must_use]
    pub const fn to_value(&self) -> f32 {
        self.curve.to
    }

    /// Whether the current leg completed.
    #[must_use]
    pub const fn is_completed(&self) -> bool {
        self.curve.completed
    }

    /// Advances the curve; returns `true` when it completed.
    pub fn step(&mut self, delta_secs: f32, reduced_motion: bool) -> bool {
        self.curve.step(delta_secs, reduced_motion)
    }
}

impl Default for Md3EnterExitCurve {
    fn default() -> Self {
        Self::settled_at(0.0)
    }
}

/// Entrance and exit transition of a spawned [`Md3Snackbar`].
///
/// Flutter drives the bar with one `250 ms` `AnimationController` and several
/// `CurvedAnimation`s over it (`material/snack_bar.dart:28-35,574-590`):
///
/// * height: `easeInOutQuart` (`Cubic(0.77, 0.0, 0.175, 1.0)`) on entry, with
///   `reverseCurve: Threshold(0.0)` — the bar keeps its full height for the
///   whole exit and collapses only when the exit completes,
/// * fade (M3 floating): `Interval(0.4, 0.6, easeInCirc)` over the single
///   parent value, so the same interval fades in on entry and — as the
///   parent reverses — back out on exit (`snack_bar.dart:578,856-866`),
/// * the separate `Interval(0.72, 1.0, fastOutSlowIn)` fade-out leg
///   (`snack_bar.dart:35,579-583`) is only wrapped around the bar on the
///   Material 2 path (`snack_bar.dart:809-811`), so the M3 mapping never
///   applies it (re-audit F02); fixed bars get no fade at all.
///
/// [`Md3SnackbarTransition::visual`] folds those curves into the
/// `(height_factor, opacity)` pair a backend paints.
///
/// The crate keeps the historical separate `enter`/`exit` fields instead of
/// Flutter's single parent value so existing hosts that write the fields
/// directly (the gallery previews) keep working; `exit` is the fraction of
/// the exit already run.
///
/// Placement-specific mapping lives in
/// [`sync_snackbar_transition_nodes_system`], keyed by the separate
/// [`Md3SnackbarBehaviorTag`] component.
///
/// Floating bars use the mapping above, while fixed bars use
/// `fastOutSlowIn` height with no fade-in (opacity 1 on entry,
/// `snack_bar.dart:867-874`), so this struct's public fields stay
/// source-compatible.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SnackbarTransition {
    /// Entrance progress in `0.0..=1.0`.
    ///
    /// Mirror of the shared [`Md3EnterExitCurve`] parent value (deprecated
    /// as a write API: hosts should drive the transition through
    /// [`Self::advance`]/[`Self::begin_exit`]; the field stays readable
    /// and writable for source compatibility).
    pub enter: f32,
    /// Exit progress in `0.0..=1.0` (mirror, see [`Self::enter`]).
    pub exit: f32,
    /// Whether the exit fade is running.
    pub exiting: bool,
    /// Whether [`Md3SnackbarShown`] was already emitted.
    pub announced: bool,
}

impl Default for Md3SnackbarTransition {
    fn default() -> Self {
        Self {
            enter: 0.0,
            exit: 0.0,
            exiting: false,
            announced: false,
        }
    }
}

impl Md3SnackbarTransition {
    /// Returns the single-parent progress Flutter's controller would hold:
    /// `enter` while entering, `1.0 - exit` once the exit is running.
    #[must_use]
    pub fn parent_progress(&self) -> f32 {
        let progress = if self.exiting {
            1.0 - fraction_or(self.exit, 0.0)
        } else {
            fraction_or(self.enter, 0.0)
        };
        progress.clamp(0.0, 1.0)
    }

    /// Returns the fade-in opacity: `Interval(0.4, 0.6, easeInCirc)` over the
    /// entrance, so the surface is fully transparent before 40 % of the
    /// `250 ms` entrance and fully opaque at 60 %.
    #[must_use]
    pub fn enter_opacity(&self) -> f32 {
        interval_cubic(self.enter, 0.4, 0.6, SNACKBAR_FADE_IN_CURVE)
    }

    /// Returns the legacy Material 2 fade-out factor: `1.0` until 72 % of
    /// the exit, then `1.0 - Interval(0.72, 1.0, fastOutSlowIn)`, reaching
    /// `0.0` at the end of the `250 ms` exit. Before [`Self::begin_exit`]
    /// the factor is `1.0`.
    ///
    /// Flutter only paints this leg on the non-Material-3 path
    /// (`material/snack_bar.dart:809-811`); the Material 3 mapping in
    /// [`Self::opacity`] does not use it. Kept for hosts that mirror the
    /// legacy curve explicitly.
    #[must_use]
    #[deprecated(
        note = "legacy Material 2 fade-out leg; the M3 mapping paints opacity() and never this factor"
    )]
    pub fn exit_opacity(&self) -> f32 {
        if !self.exiting {
            return 1.0;
        }
        (1.0 - interval_cubic(self.exit, 0.72, 1.0, FAST_OUT_SLOW_IN_CURVE)).clamp(0.0, 1.0)
    }

    /// Returns the painted opacity in `0.0..=1.0` for the floating M3
    /// mapping: the fade-in interval `Interval(0.4, 0.6, easeInCirc)` over
    /// the single parent value ([`Self::parent_progress`]), exactly like
    /// Flutter's one `CurvedAnimation` (`snack_bar.dart:578`).
    ///
    /// Because the parent reverses on exit, the same interval is the exit
    /// fade — no separate fade-out leg exists in Material 3 (re-audit F02).
    #[must_use]
    pub fn opacity(&self) -> f32 {
        interval_cubic(self.parent_progress(), 0.4, 0.6, SNACKBAR_FADE_IN_CURVE).clamp(0.0, 1.0)
    }

    /// Returns the painted height factor in `0.0..=1.0`.
    ///
    /// On entry this is `easeInOutQuart(enter)`. On exit the Flutter
    /// `reverseCurve: Threshold(0.0)` keeps the factor at `1.0` while any of
    /// the exit remains and collapses it to `0.0` only at completion.
    #[must_use]
    pub fn height_factor(&self) -> f32 {
        if self.exiting {
            threshold_zero(1.0 - fraction_or(self.exit, 0.0))
        } else {
            sample_cubic(SNACKBAR_HEIGHT_CURVE, fraction_or(self.enter, 0.0))
        }
    }

    /// Returns the painted `(height_factor, opacity)` pair of the v2 mapping.
    #[must_use]
    pub fn visual(&self) -> (f32, f32) {
        (self.height_factor(), self.opacity())
    }

    /// Starts the exit fade.
    ///
    /// The exit seeds from the current entrance progress
    /// (`exit = 1.0 - enter`) so [`Self::parent_progress`] — and with it
    /// the painted height/opacity — is continuous when a snackbar is
    /// dismissed mid-entrance instead of jumping to the fully-shown
    /// parent value.
    pub fn begin_exit(&mut self) {
        // Seed from the current parent progress BEFORE flipping
        // `exiting`: `parent_progress` derives from `enter` while not
        // exiting and from `1.0 - exit` once exiting, so reading it after
        // the flip would seed the exit leg at 1.0 (the stale `exit`
        // mirror) and jump the painted progress mid-entrance.
        let current = self.parent_progress();
        self.exiting = true;
        // Drive the exit leg through the shared enter/exit curve: seeded
        // at the current parent progress, travelling to 0 at the fixed
        // controller rate, then mirrored back into `exit`.
        let mut curve = Md3EnterExitCurve::new(
            current,
            0.0,
            SNACKBAR_TRANSITION_DURATION_SECS * current,
            EasingCurve::Linear,
        );
        let _ = curve.step(0.0, false);
        self.exit = (1.0 - curve.value().clamp(0.0, 1.0)).clamp(0.0, 1.0);
    }

    /// Advances the entrance and exit progress.
    ///
    /// Reduced Motion jumps straight to the end state, mirroring Flutter's
    /// `accessibleNavigation` path that drops both transitions.
    pub fn advance(&mut self, delta_secs: f32, reduced_motion: bool) {
        if reduced_motion {
            self.enter = 1.0;
            if self.exiting {
                self.exit = 1.0;
            }
            return;
        }
        if !delta_secs.is_finite() || delta_secs <= 0.0 {
            return;
        }
        // Step the shared enter/exit curve (seeded from the mirror fields,
        // which hosts may pose directly) and mirror the result back, so
        // the curve owns the clock while the public fields stay readable.
        if self.exiting {
            let current = self.parent_progress();
            let mut curve = Md3EnterExitCurve::new(
                current,
                0.0,
                SNACKBAR_TRANSITION_DURATION_SECS * current,
                EasingCurve::Linear,
            );
            let _ = curve.step(delta_secs, false);
            self.exit = (1.0 - curve.value().clamp(0.0, 1.0)).clamp(0.0, 1.0);
            self.enter = (self.enter + delta_secs / SNACKBAR_TRANSITION_DURATION_SECS).min(1.0);
        } else {
            let current = fraction_or(self.enter, 0.0);
            let mut curve = Md3EnterExitCurve::new(
                current,
                1.0,
                SNACKBAR_TRANSITION_DURATION_SECS * (1.0 - current).max(0.0),
                EasingCurve::Linear,
            );
            let _ = curve.step(delta_secs, false);
            self.enter = curve.value().clamp(0.0, 1.0);
        }
    }
}

/// Placement tag of a spawned snackbar surface.
///
/// Kept as a separate component (instead of a new field on the public
/// [`Md3SnackbarTransition`]) so the sync system can select the Flutter
/// fixed-bar mapping (`fastOutSlowIn` height, no fade-in) without breaking
/// hosts that construct transition literals directly (md-surfaces F23).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SnackbarBehaviorTag {
    /// Fixed or floating placement of the surface.
    pub behavior: Md3SnackbarBehavior,
}

impl Md3SnackbarBehaviorTag {
    /// Creates a tag for `behavior`.
    #[must_use]
    pub const fn new(behavior: Md3SnackbarBehavior) -> Self {
        Self { behavior }
    }
}

/// Marker on the snackbar action button, used by the overflow measurement
/// in [`sync_snackbar_transition_nodes_system`] (F24).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SnackbarActionButton;

/// Emitted once when a spawned snackbar finishes its entrance transition.
///
/// This is the Bevy equivalent of Flutter's `SnackBar.onVisible` callback:
/// [`emit_snackbar_shown_system`] triggers it on the snackbar surface entity
/// when [`Md3SnackbarTransition::enter`] reaches `1.0`.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SnackbarShown {
    /// The snackbar surface entity.
    pub entity: Entity,
}

/// Marker for the snackbar close button, used by the close observer.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3SnackbarCloseButton;

/// Marker on the trailing-controls row.
///
/// Groups the action and close controls (`maybeActionAndIcon`,
/// `snack_bar.dart:765-787`): beside the message normally, end-aligned in
/// its own row when the action overflows.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct Md3SnackbarTrailingRow;

/// One snackbar waiting in, or shown by, a [`Md3SnackbarQueue`].
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3SnackbarEntry {
    /// Stable queue identifier.
    pub id: u64,
    /// Message text.
    pub message: String,
    /// Optional action button.
    pub action: Option<Md3SnackbarAction>,
    /// Entity of the spawned action button (WP-14).
    ///
    /// Populated by the spawn path on the surface component once the
    /// action `Button` exists, so a host can observe [`Activate`] on it
    /// directly (Flutter's `SnackBarAction.onPressed`,
    /// `material/snack_bar.dart:96,137`) instead of the entry carrying a
    /// callback.
    ///
    /// `None` before spawn, in the queued (not yet spawned) entry, and for
    /// snackbars without an action; the messenger/queue copy keeps `None` —
    /// hosts read it from the spawned surface.
    ///
    /// [`Activate`]: crate::core::events::Activate
    pub action_entity: Option<Entity>,
    /// Whether swipe dismiss is enabled.
    pub dismissive: bool,
    /// Visible duration in seconds, or `None` for a snackbar without a
    /// timeout. Independent of [`Self::persist`], mirroring Flutter's
    /// separate `duration` / `persist` constructor parameters
    /// (`material/snack_bar.dart:290-303`).
    pub duration_secs: Option<f32>,
    /// Whether the snackbar stays until dismissed instead of expiring on
    /// its timer (Flutter `SnackBar.persist`, defaulting to
    /// `action != null` when unset, `snack_bar.dart:303`). A persistent
    /// snackbar's timer never runs; its `duration_secs` is retained but
    /// inert.
    pub persist: bool,
    /// Elapsed visible time in seconds. Only advances while the entry is
    /// not persistent and only after its entrance has completed (the
    /// queue/messenger systems gate the advance on the surface
    /// transition, like Flutter's timer created on animation completion,
    /// `material/scaffold.dart:407-412`).
    pub elapsed_secs: f32,
    /// Entity that receives `Md3Dismissed` when the timer expires.
    pub entity: Option<Entity>,
    /// Fixed or floating placement.
    pub behavior: Md3SnackbarBehavior,
    /// Whether the trailing close affordance is shown.
    pub show_close_icon: bool,
    /// Optional floating width in device-independent pixels.
    pub width_dp: Option<f32>,
    /// Explicit fill colour overriding [`Self::container_color`].
    pub background_color: Option<Color>,
    /// Explicit foreground colour for the message text and the action
    /// label (WP-14, Flutter `SnackBarAction.textColor`,
    /// `material/snack_bar.dart:93,107-118`), detaching both texts from
    /// their theme bindings.
    ///
    /// Custom content spawned through
    /// [`Md3Snackbar::spawn_with_content`] paints itself, so the
    /// override only reaches the default message text and the action
    /// label.
    ///
    /// [`Md3Snackbar::spawn_with_content`]: super::snackbar::Md3Snackbar::spawn_with_content
    pub foreground_color: Option<Color>,
    /// Optional content padding override (Flutter `SnackBar.padding`).
    pub padding_override: Option<Md3EdgeInsets>,
    /// Optional elevation override (Flutter `SnackBar.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Optional corner-radius override in dp (Flutter `SnackBar.shape`).
    pub shape_radius_override: Option<f32>,
    /// Swipe-to-dismiss direction (Flutter `dismissDirection`, default down).
    pub dismiss_direction: Md3SnackbarDismissDirection,
    /// Extra bottom inset in dp added to the floating margin (standalone
    /// hosts; scaffold-hosted surfaces get the safe-area inset from the
    /// scaffold host instead).
    pub bottom_inset_dp: f32,
    /// Builder component-theme overrides (`SnackBarThemeData`,
    /// WP-24-5); the spawn path fills them from
    /// `Md3Theme::snack_bar_theme` per field.
    pub theme_data: Option<crate::foundations::component_themes_more::Md3SnackBarThemeData>,
}

impl Md3SnackbarEntry {
    /// Returns the action label, when an action button is configured.
    #[must_use]
    pub fn action(&self) -> Option<&str> {
        self.action.as_ref().map(|action| action.label.as_str())
    }

    /// Returns `true` when the snackbar can be dismissed by the user.
    #[must_use]
    pub const fn is_dismissible(&self) -> bool {
        self.dismissive
    }

    /// Returns `true` when the snackbar stays until dismissed: either it
    /// is persistent (Flutter `persist`) or it carries no duration at all.
    #[must_use]
    pub const fn is_persistent(&self) -> bool {
        self.persist || self.duration_secs.is_none()
    }

    /// Returns `true` for a floating snackbar.
    #[must_use]
    pub const fn is_floating(&self) -> bool {
        self.behavior.is_floating()
    }

    /// Returns `true` when the entry paints a trailing close affordance.
    #[must_use]
    pub const fn has_close_icon(&self) -> bool {
        self.show_close_icon
    }

    /// Returns the remaining visible time in seconds, or `None` when the
    /// snackbar is persistent (its timer never runs) or has no duration.
    #[must_use]
    pub const fn remaining_secs(&self) -> Option<f32> {
        if self.persist {
            return None;
        }
        let Some(duration) = self.duration_secs else {
            return None;
        };
        Some((duration - self.elapsed_secs).max(0.0))
    }

    /// Returns `true` once the visibility timer has elapsed. A persistent
    /// snackbar never expires.
    #[must_use]
    pub const fn is_expired(&self) -> bool {
        !self.persist
            && matches!(
                self.duration_secs,
                Some(duration) if self.elapsed_secs >= duration
            )
    }

    /// Whether the entry expires on its own, so its timer has to run.
    #[must_use]
    pub const fn has_timer(&self) -> bool {
        !self.persist && self.duration_secs.is_some()
    }

    /// Advances the visibility timer and returns `true` when it expired.
    ///
    /// A persistent snackbar's timer never runs (Flutter only creates the
    /// dismissal timer for non-persistent bars), so elapsed time stays
    /// frozen and the return is always `false`.
    #[must_use]
    pub const fn advance(&mut self, delta_secs: f32) -> bool {
        if !self.has_timer() {
            return false;
        }
        if delta_secs.is_finite() && delta_secs > 0.0 {
            self.elapsed_secs += delta_secs;
        }
        self.is_expired()
    }

    /// Resolves the snackbar surface role.
    #[must_use]
    pub const fn container_color(scheme: &Md3ColorScheme) -> Color {
        scheme.inverse_surface
    }

    /// Resolves the message text role.
    #[must_use]
    pub const fn text_color(scheme: &Md3ColorScheme) -> Color {
        scheme.inverse_on_surface
    }

    /// Resolves the action button role.
    #[must_use]
    pub const fn action_color(scheme: &Md3ColorScheme) -> Color {
        scheme.inverse_primary
    }

    /// Returns the snackbar surface token.
    #[must_use]
    pub const fn container_token() -> SemanticToken {
        SemanticToken::InverseSurface
    }

    /// Returns the snackbar message token.
    #[must_use]
    pub const fn text_token() -> SemanticToken {
        SemanticToken::InverseOnSurface
    }

    /// Returns the snackbar action token.
    #[must_use]
    pub const fn action_token() -> SemanticToken {
        SemanticToken::InversePrimary
    }
}

/// FIFO queue of snackbars shown one at a time.
///
/// The queue is a [`Resource`] so every snackbar in the application shares one
/// ordering and one visible slot. Pushing appends to the back; the front entry
/// is the current snackbar. [`Self::advance_timer`] expires the front entry and
/// returns it so a system can emit `Md3Dismissed`.
///
/// Rich (widget) content is a direct-spawn feature only (WP-14):
/// [`Md3Snackbar::spawn_with_content`](super::snackbar::Md3Snackbar::spawn_with_content)
/// runs a one-shot closure over the content row, and a closure cannot be
/// stored in the `Clone` queue entry, so queued/messenger snackbars stay
/// string-message based (Flutter's `content` widget,
/// `material/snack_bar.dart:306-310`, has no queued equivalent here).
///
/// Hosts needing custom content spawn it directly and drive dismissal
/// through the returned surface / [`Self::action_entity`] on its entry.
///
/// [`Self::action_entity`]: Md3SnackbarEntry::action_entity
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct Md3SnackbarQueue {
    entries: VecDeque<Md3SnackbarEntry>,
    next_id: u64,
}

impl Md3SnackbarQueue {
    /// Appends `snackbar` and returns its assigned id.
    #[must_use]
    pub fn push(&mut self, snackbar: Md3Snackbar) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.entries.push_back(snackbar.into_entry(id));
        id
    }

    /// Removes the entry with `id`, wherever it sits in the queue.
    #[must_use]
    pub fn dismiss(&mut self, id: u64) -> Option<Md3SnackbarEntry> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        self.entries.remove(index)
    }

    /// Removes the entry associated with `entity`, wherever it sits in the
    /// queue.
    ///
    /// `entity` is the [`Md3Snackbar::for_entity`] target that observes
    /// `Md3Dismissed`. Snackbars without an associated entity are matched by
    /// message instead; see [`Self::dismiss_current`].
    #[must_use]
    pub fn dismiss_for_entity(&mut self, entity: Entity) -> Option<Md3SnackbarEntry> {
        let index = self
            .entries
            .iter()
            .position(|entry| entry.entity == Some(entity))?;
        self.entries.remove(index)
    }

    /// Removes and returns the currently visible entry.
    #[must_use]
    pub fn dismiss_current(&mut self) -> Option<Md3SnackbarEntry> {
        self.entries.pop_front()
    }

    /// Advances the visible entry's timer.
    ///
    /// Returns the expired entry after removing it from the queue, or `None`
    /// while the current snackbar is still visible.
    #[must_use]
    pub fn advance_timer(&mut self, delta_secs: f32) -> Option<Md3SnackbarEntry> {
        let expired = self.entries.front_mut()?.advance(delta_secs);
        if expired {
            self.entries.pop_front()
        } else {
            None
        }
    }

    /// Returns the currently visible entry.
    #[must_use]
    pub fn current(&self) -> Option<&Md3SnackbarEntry> {
        self.entries.front()
    }

    /// Returns the currently visible entry for mutation.
    #[must_use]
    pub fn current_mut(&mut self) -> Option<&mut Md3SnackbarEntry> {
        self.entries.front_mut()
    }

    /// Returns the number of queued snackbars.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no snackbar is queued.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns `true` when `id` is still queued.
    #[must_use]
    pub fn contains(&self, id: u64) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// Removes every queued snackbar.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Removes every waiting entry behind the front, returning them in
    /// queue order.
    ///
    /// This is the queue operation behind Flutter's
    /// `ScaffoldMessengerState.clearSnackBars`, which keeps the current
    /// snackbar (and hides it) while dropping everything queued behind
    /// it (`material/scaffold.dart:461-472`).
    #[must_use]
    pub fn remove_waiting(&mut self) -> Vec<Md3SnackbarEntry> {
        self.entries.drain(1..).collect()
    }

    /// Returns the next id that will be assigned.
    #[must_use]
    pub const fn next_id(&self) -> u64 {
        self.next_id
    }
}

/// Marker identifying a snackbar surface spawned standalone (not through
/// a queue).
///
/// Standalone surfaces are owned by their host spawn call, so nobody
/// despawns them when their exit finishes unless the surface's own
/// `Md3Dismissed` started that exit (see [`Md3StandaloneDismissed`]):
/// [`despawn_exited_standalone_snackbars_system`] owns only that final step.
///
/// Queued/messenger-hosted surfaces never carry the marker — the messenger
/// sync despawns those when the entry leaves its queue.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StandaloneSnackbar;

/// Arming marker installed by the surface's own-`Md3Dismissed` observer
/// (`on_snackbar_self_dismissed` in `snackbar.rs`) when that dismissal is
/// what starts the exit transition of a [`Md3StandaloneSnackbar`].
///
/// The marker is what separates teardown-owning dismissals from
/// host-remaining exits: a swipe dismissal (the foundation dismissible
/// observer begins the exit before reporting `Md3Dismissed`) and a direct
/// [`Md3SnackbarTransition::begin_exit`] pose never arm it, so those
/// surfaces stay host-owned exactly as before the standalone lifecycle
/// existed.
///
/// Only a self-dismissal that initiates the exit opts the surface into
/// auto-despawn at exit completion.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StandaloneDismissed;

/// Despawns standalone snackbars whose self-dismissal exit completed.
///
/// A standalone surface starts (and arms teardown for) its exit from its
/// own `Md3Dismissed` observer (`on_snackbar_self_dismissed` in
/// `snackbar.rs`); once the exit progress reaches `1.0` the surface is
/// removed so a dismissed standalone snackbar does not linger painted at
/// height factor zero forever.
///
/// Exits begun by the swipe-dismissal observer or posed directly via
/// [`Md3SnackbarTransition::begin_exit`] are not armed and keep their
/// historical host-owned lifetime.
pub fn despawn_exited_standalone_snackbars_system(
    mut commands: Commands,
    surfaces: Query<
        (Entity, &Md3SnackbarTransition),
        (With<Md3StandaloneSnackbar>, With<Md3StandaloneDismissed>),
    >,
    parents: Query<&ChildOf>,
    clip_wrappers: Query<(), With<Md3SnackbarClipWrapper>>,
) {
    for (entity, transition) in &surfaces {
        if transition.exiting && transition.exit >= 1.0 {
            // Despawn the clip wrapper (which owns the surface) so no
            // empty wrapper with the surface's inset padding is left behind.
            let root = parents.get(entity).map_or(entity, ChildOf::parent);
            let root = if clip_wrappers.get(root).is_ok() {
                root
            } else {
                entity
            };
            commands.entity(root).despawn();
        }
    }
}

/// Advances every snackbar entrance/exit transition.
///
/// Missing [`Time`] and [`Md3Theme`] resources are tolerated so the system runs
/// headless. Reduced Motion snaps to the end state, like Flutter's
/// `accessibleNavigation` path. The advance runs on a copy with
/// `set_if_neq`, so a completed transition marks nothing changed.
pub fn advance_snackbar_transitions_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut transitions: Query<&mut Md3SnackbarTransition>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    for mut transition in &mut transitions {
        let current: &Md3SnackbarTransition = &transition;
        let mut next = *current;
        next.advance(delta_secs, reduced_motion);
        transition.set_if_neq(next);
    }
}

/// Clip wrapper around a snackbar surface.
///
/// Mirrors Flutter's `ClipRect` around the bar (`snack_bar.dart` ›
/// `Hero`/`ClipRect`/`Align(heightFactor:)`): the wrapper carries the
/// floating inset as its padding (Flutter's `Padding(padding: margin, …)`
/// inside the `ClipRect`, `snack_bar.dart:818-823,880`) plus the surface's
/// width, grows and shrinks with the surface's animated height, and clips
/// everything inside it — including the elevation shadow — to its padding
/// box. A fixed bar therefore casts no shadow above its top edge, exactly
/// as Flutter paints it; a floating bar's shadow stays visible inside the
/// inset padding but not past the wrapper. Teardown despawns the wrapper
/// (which takes the surface with it), never the surface alone.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SnackbarClipWrapper;

/// Full-height content wrapper inside a snackbar's clip surface.
///
/// The wrapper never shrinks (`flex_shrink: 0`), so its laid-out height is
/// the bar's natural height at every reveal fraction; the surface clips
/// it with an animated explicit height (Flutter's `Align(heightFactor:)`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SnackbarClipContent;

/// Natural-height fallback of the clip content before its first layout.
///
/// The content row is spawned with `min_height: 48dp` (the bar's minimum
/// footprint: 20dp line + 2 x 14dp vertical padding), so a measured
/// height of `0` can only mean "not laid out yet".
///
/// Deriving the surface's first explicit height from that `0` (or leaving
/// the surface `Auto` under an out-of-flow child) pinned the shown surface at
/// `0px` (C07-1/C08-1); using the guaranteed minimum until the first real
/// measurement lands lets the entrance reveal start from the bar's
/// minimum height and switch to the exact measured height next frame.
const SNACKBAR_CLIP_CONTENT_MIN_HEIGHT_DP: f32 = 48.0;

/// Mirrors the snackbar transition onto the painted surface.
///
/// Opacity follows [`Md3SnackbarTransition::opacity`]. The height reveal
/// is a clip, mirroring Flutter's `Align(heightFactor:)`: the surface
/// carries `Overflow::clip()` and an animated explicit height
/// (`natural height × height_factor`, auto once fully shown), while the
/// [`Md3SnackbarClipContent`] wrapper inside keeps its natural height and
/// is clipped by the surface. The Y scale stays at `1.0` (no squash).
///
/// Re-solves a disabled snack-bar action label's tint on a theme
/// change: the label paints the solved `inverseOnSurface` tint over
/// the bar surface directly (no binding), and the solved alpha is
/// scheme-dependent. Gated on the theme change; writes only on
/// difference.
pub fn sync_snackbar_disabled_action_system(
    theme: Option<Res<Md3Theme>>,
    entries: Query<&Md3SnackbarEntry>,
    children: Query<&Children>,
    mut texts: Query<&mut bevy::text::TextColor>,
) {
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let scheme = theme.color_scheme();
    for entry in &entries {
        let Some(action) = &entry.action else {
            continue;
        };
        if action.enabled {
            continue;
        }
        let Some(button) = entry.action_entity else {
            continue;
        };
        let backdrop_token = entry
            .theme_data
            .clone()
            .unwrap_or_default()
            .filled_from_opt(theme.snack_bar_theme.as_ref())
            .background_color
            .unwrap_or(SemanticToken::InverseSurface);
        let expected = srgb_matched_color(
            scheme.color(SemanticToken::InverseOnSurface),
            scheme.color(backdrop_token),
            DISABLED_CONTENT_OPACITY,
        );
        let Ok(kids) = children.get(button) else {
            continue;
        };
        // The label sits under the painted surface inside the pickable
        // footprint root, one level below the button entity: check the
        // direct children and their children.
        for kid in kids.iter().copied() {
            if let Ok(mut color) = texts.get_mut(kid)
                && color.0 != expected
            {
                color.0 = expected;
            }
            if let Ok(grandkids) = children.get(kid) {
                for grandkid in grandkids.iter().copied() {
                    if let Ok(mut color) = texts.get_mut(grandkid)
                        && color.0 != expected
                    {
                        color.0 = expected;
                    }
                }
            }
        }
    }
}

/// Re-asserts the snackbar clip-content row's in-flow geometry.
///
/// The communication plugin registers this system in `PostUpdate` before
/// `UiSystems::Layout`: the foundation dismissible slot sync (in
/// `Update`) rewrites the clip-content row's offsets while a swipe
/// travels, and this sync re-asserts the row's authored in-flow geometry
/// (`Relative`, auto height/offsets, inherited visibility) afterwards.
///
/// That way the layout pass always sees the row contributing its natural
/// height to the surface — the swipe travel itself lands on the surface
/// node from the dismissible stepper, never on the row.
#[allow(clippy::too_many_lines)]
pub fn sync_snackbar_transition_nodes_system(
    mut surfaces: Query<
        (
            &Md3SnackbarTransition,
            &mut UiOpacity,
            Option<&mut UiTransform>,
            &mut Node,
            &Children,
            Option<&Md3SnackbarBehaviorTag>,
            Option<&Md3SnackbarEntry>,
        ),
        (
            Without<Md3SnackbarClipContent>,
            Without<Md3SnackbarActionButton>,
        ),
    >,
    mut clip_contents: Query<
        (&ComputedNode, &mut Node, Option<&mut Visibility>),
        (
            With<Md3SnackbarClipContent>,
            Without<Md3SnackbarTransition>,
            Without<Md3SnackbarActionButton>,
            Without<Md3SnackbarCloseButton>,
        ),
    >,
    action_computeds: Query<&ComputedNode, With<Md3SnackbarActionButton>>,
    close_computeds: Query<
        &ComputedNode,
        (
            With<Md3SnackbarCloseButton>,
            Without<Md3SnackbarActionButton>,
            Without<Md3SnackbarClipContent>,
        ),
    >,
    mut trailing_rows: Query<
        (&ComputedNode, &mut Node),
        (
            With<Md3SnackbarTrailingRow>,
            Without<Md3SnackbarTransition>,
            Without<Md3SnackbarClipContent>,
            Without<Md3SnackbarActionButton>,
            Without<Md3SnackbarCloseButton>,
        ),
    >,
    content_children: Query<&Children>,
) {
    for (transition, mut opacity, transform, mut node, children, tag, entry) in &mut surfaces {
        // F23: fixed bars animate height with `fastOutSlowIn` and never fade
        // (opacity 1 on entry and exit alike — Flutter wraps fixed M3 bars
        // in no `FadeTransition` at all, `snack_bar.dart:867-874`); floating
        // bars keep the M3 mapping in [`Md3SnackbarTransition::visual`]
        // (re-audit F02: the legacy fade-out leg is not painted in M3).
        let (height_factor, next_opacity) = match tag {
            Some(tag) if !tag.behavior.is_floating() => {
                let height = if transition.exiting {
                    fast_out_slow_in(transition.parent_progress())
                } else {
                    fast_out_slow_in(transition.enter)
                };
                (height, 1.0)
            }
            _ => transition.visual(),
        };
        if (opacity.0 - next_opacity).abs() > f32::EPSILON {
            opacity.0 = next_opacity;
        }
        if let Some(mut transform) = transform
            && transform.scale != Vec2::ONE
        {
            transform.scale = Vec2::ONE;
        }
        let content_entity = children
            .iter()
            .find(|child| clip_contents.get(**child).is_ok())
            .copied();
        let measured = content_entity
            .and_then(|content| clip_contents.get(content).ok())
            .map_or(0.0, |(computed, _, _)| {
                computed.size().y * computed.inverse_scale_factor()
            });
        // Before the first layout the row measures 0 while its spawn
        // guarantees a 48dp minimum, so derive the reveal height from
        // that minimum instead of pinning the surface at `Px(0)` (which
        // also risks the `Auto` shown state resolving against an
        // unmeasured row — C07-1/C08-1).
        let measured = if measured > 0.0 {
            measured
        } else {
            SNACKBAR_CLIP_CONTENT_MIN_HEIGHT_DP
        };
        let next_height = if height_factor >= 1.0 {
            Val::Auto
        } else {
            Val::Px(measured * height_factor)
        };
        if node.height != next_height {
            node.height = next_height;
        }

        // F24 + re-audit F12: when the trailing controls together need
        // more than 25 % of the content width (Flutter's combined
        // `actionAndIconWidth` against `actionOverflowThreshold`,
        // `snack_bar.dart:714-740` — the close icon counts towards the
        // metric, not just the action), flip the one-line row into a
        // column with the trailing controls end-aligned below the
        // message instead of squeezing the text.
        if let Some(content) = content_entity
            && let Ok((content_computed, mut content_node, content_visibility)) =
                clip_contents.get_mut(content)
        {
            // Re-assert the row's authored in-flow geometry before layout
            // (see the system doc): a relative, auto-sized row is what
            // gives the `Auto`-height surface its natural height, and the
            // swipe travel belongs to the surface node, not the row.
            if content_node.position_type != PositionType::Relative {
                content_node.position_type = PositionType::Relative;
            }
            if content_node.height != Val::Auto {
                content_node.height = Val::Auto;
            }
            if content_node.left != Val::Auto {
                content_node.left = Val::Auto;
            }
            if content_node.right != Val::Auto {
                content_node.right = Val::Auto;
            }
            if content_node.top != Val::Auto {
                content_node.top = Val::Auto;
            }
            if content_node.bottom != Val::Auto {
                content_node.bottom = Val::Auto;
            }
            if let Some(mut visibility) = content_visibility
                && *visibility != Visibility::Inherited
            {
                *visibility = Visibility::Inherited;
            }
            let content_width = content_computed.size().x * content_computed.inverse_scale_factor();
            // The trailing controls live in one sub-row (`maybeActionAndIcon`,
            // `snack_bar.dart:765-787`): beside the message normally, or as a
            // single end-aligned row under it when the action overflows —
            // never one control per line.
            let trailing_entity = content_children
                .get(content)
                .ok()
                .and_then(|grandchildren| {
                    grandchildren
                        .iter()
                        .find(|grandchild| trailing_rows.get(**grandchild).is_ok())
                        .copied()
                });
            let trailing_children =
                trailing_entity.and_then(|trailing| content_children.get(trailing).ok());
            let action_entity = trailing_children.and_then(|grandchildren| {
                grandchildren
                    .iter()
                    .find(|grandchild| action_computeds.get(**grandchild).is_ok())
                    .copied()
            });
            let close_entity = trailing_children.and_then(|grandchildren| {
                grandchildren
                    .iter()
                    .find(|grandchild| close_computeds.get(**grandchild).is_ok())
                    .copied()
            });
            let action_width = action_entity
                .and_then(|action| action_computeds.get(action).ok())
                .map_or(0.0, |computed| {
                    computed.size().x * computed.inverse_scale_factor()
                });
            // Flutter's overflow metric (`snack_bar.dart:714-740`) is NOT the
            // laid-out button widths: it is the action *text* width plus
            // `actionHorizontalMargin` (`padding.right / 2`), plus the close
            // icon's 24dp size — the `?? 0 + iconHorizontalMargin` term loses
            // to `iconSize` by operator precedence, so the icon margin never
            // counts. Measuring the full painted boxes instead (action text
            // + its button padding, a 40dp close button + margins) overstates
            // the trailing width by ~24dp and flipped the sample's 412dp-wide
            // floating bar (real ratio ~0.18, measured ~0.27) into a column.
            // The action button's own horizontal padding is the full
            // `horizontal_padding` per side (see its spawn; the
            // `actionHorizontalMargin` sits outside the laid-out box), so
            // the text width is the laid-out width minus twice the
            // behavior's horizontal padding; the denominator is the bar
            // width, which the 100%-wide content row spans.
            let horizontal_padding = tag.map_or_else(
                || entry.map_or(16.0, |entry| entry.behavior.horizontal_padding_dp()),
                |tag| tag.behavior.horizontal_padding_dp(),
            );
            let margin_padding_right = entry
                .and_then(|entry| entry.padding_override)
                .map_or(horizontal_padding, |insets| insets.right.max(0.0));
            let mut trailing_width = 0.0;
            if action_entity.is_some() {
                let text_width = 2.0f32.mul_add(-horizontal_padding, action_width).max(0.0);
                trailing_width += text_width + margin_padding_right / 2.0;
            }
            if close_entity.is_some() {
                trailing_width += SNACKBAR_CLOSE_OVERFLOW_WIDTH_DP;
            }
            let overflowed = content_width > 0.0
                && trailing_width > 0.0
                && trailing_width / content_width > SNACKBAR_ACTION_OVERFLOW_THRESHOLD;
            let next_direction = if overflowed {
                bevy::ui::FlexDirection::Column
            } else {
                bevy::ui::FlexDirection::Row
            };
            if content_node.flex_direction != next_direction {
                content_node.flex_direction = next_direction;
            }
            let next_align = if overflowed {
                bevy::ui::AlignSelf::End
            } else {
                bevy::ui::AlignSelf::Auto
            };
            if let Some(trailing) = trailing_entity
                && let Ok((_, mut trailing_node)) = trailing_rows.get_mut(trailing)
                && trailing_node.align_self != next_align
            {
                trailing_node.align_self = next_align;
            }
        }
    }
}

/// Trailing overflow threshold.
///
/// Combined trailing-width fraction above which the snackbar flips
/// its trailing controls below the message.
///
/// Flutter's `actionOverflowThreshold` (default `0.25`,
/// `snack_bar.dart:735-740`) measures the action and the close icon
/// combined against the content width.
pub const SNACKBAR_ACTION_OVERFLOW_THRESHOLD: f32 = 0.25;

/// Close-icon contribution to Flutter's overflow numerator: the icon's
/// 24dp `iconSize` (`snack_bar.dart:725` — see the precedence note in
/// [`sync_snackbar_transition_nodes_system`]).
const SNACKBAR_CLOSE_OVERFLOW_WIDTH_DP: f32 = 24.0;

/// Emits [`Md3SnackbarShown`] once when the entrance transition completes.
///
/// `onVisible` in Flutter fires when the snackbar has finished animating in;
/// the `announced` flag on the transition makes the event one-shot.
pub fn emit_snackbar_shown_system(
    mut transitions: Query<(Entity, &mut Md3SnackbarTransition)>,
    mut commands: Commands,
) {
    for (entity, mut transition) in &mut transitions {
        if !transition.announced && transition.enter >= 1.0 {
            transition.announced = true;
            commands.trigger(Md3SnackbarShown { entity });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Md3SnackbarTransition;

    #[test]
    fn begin_exit_mid_entrance_keeps_parent_progress_continuous() {
        let mut transition = Md3SnackbarTransition::default();
        transition.advance(0.125, false);
        let before = transition.parent_progress();
        transition.begin_exit();
        assert!(
            (transition.parent_progress() - before).abs() < 1e-6,
            "parent progress must not jump when exiting mid-entrance"
        );
        assert!((transition.exit - 0.5).abs() < 1e-6);
    }
}

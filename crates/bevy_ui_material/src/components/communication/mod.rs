//! Material Design 3 communication components.
//!
//! The module bundles the status and feedback components of the Communication
//! category:
//!
//! * [`Md3Badge`] — small dot and large labelled/count badges.
//! * [`Md3ProgressIndicator`] — linear and circular determinate or
//!   indeterminate progress with flat and Expressive wavy tracks, optional
//!   four-colour cycling, and per-instance colour overrides.
//! * [`Md3LoadingIndicator`] — contained or uncontained Expressive shape-morph
//!   loader. Pull-to-refresh gestures live on
//!   [`Md3RefreshIndicatorState`], not on the loader.
//! * [`Md3Snackbar`] and [`Md3SnackbarQueue`] — queued transient messages with
//!   optional action buttons, a close affordance, fixed or floating placement,
//!   and the `250 ms` entrance transition.
//! * [`Md3Tooltip`] — plain and rich tooltips with hover and long-press delays
//!   and clickable rich-tooltip actions.
//! * [`Md3Banner`] — persistent, action-bearing banner at the top of a surface.
//! * [`Md3CircleAvatar`] — circular initials avatar in the primary container.
//! * [`Md3RefreshIndicator`] — pull-to-refresh drag, arm, and spin state
//!   machine.
//!
//! [`Md3CommunicationPlugin`] registers the shared snackbar queue and the
//! frame systems that expire snackbars, advance their transitions, advance
//! indicator/refresh animations, keep the spawned progress/loading/refresh
//! nodes in sync with their state, and drive tooltip visibility from the
//! picking interaction.
//!
//! # Theme snapshot contract
//!
//! Like the containment and actions categories, these builders snapshot
//! geometry and colours from the [`Md3Theme`] at spawn
//! (`builder.spawn(commands, parent, theme)`); later theme changes do not
//! relayout already-spawned surfaces.
//!
//! Runtime changes go through the state components the spawn installs
//! (`Md3ProgressState`, `Md3TooltipState`, the snackbar entry/transition, …).

pub mod avatar;
pub mod banner;
pub mod feedback;
pub mod indicators;
pub mod refresh;

use bevy_ui_foundation::numeric::positive_or;
use std::collections::HashMap;

use bevy::app::{App, Plugin, PostUpdate, Update};
use bevy::color::Alpha as _;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::{Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::picking::hover::{Hovered, PickingInteraction};
use bevy::prelude::{TextColor, Visibility};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, BorderColor, ComputedNode, Node, UiRect, UiSystems, Val};
use bevy_ui_foundation::UiOpacity;
use bevy_ui_foundation::display::{BaseBackgroundColor, BaseTextColor};
use bevy_ui_foundation::input::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal,
};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::interaction::Md3InteractionState;
use crate::foundations::state_layer::{srgb_blended_color, srgb_matched_alpha};
use crate::foundations::theme::{Md3Theme, ThemeBorderColor};

use crate::effects::circular_arc::{Md3ArcCapMode, Md3CircularArcPaint};

use indicators::{
    Md3ProgressArcLayer, Md3ProgressEndStopNode, Md3ProgressFillNode, Md3ProgressRingNode,
    Md3ProgressRuntimeRegistered, Md3ProgressTrackLayer, Md3ProgressTrackSegmentNode,
    animate_indeterminate_rings_system, circular_arc_border_with_stroke,
    linear_track_segment_insets, mirror_progress_segment, progress_arc_paint,
    progress_fill_segment, sync_circular_wave_dots_system, sync_loading_paint_system,
    sync_progress_arc_layer_node, sync_progress_wave_nodes_system,
};

pub use avatar::{
    AVATAR_TRANSITION_DURATION_SECS, DEFAULT_AVATAR_RADIUS_DP, Md3CircleAvatar,
    Md3CircleAvatarState, Md3CircleAvatarTransition,
};
pub use banner::{
    BANNER_ACTION_BAR_PADDING_DP, BANNER_ACTION_GAP_DP, BANNER_MAX_CONTENT_TEXT_SCALE,
    BANNER_MIN_ACTION_BAR_HEIGHT_DP, BANNER_TRANSITION_DURATION_SECS, Md3Banner, Md3BannerAction,
    Md3BannerActionButton, Md3BannerActionPressed, Md3BannerState, Md3BannerTransition,
};
pub use feedback::{
    DEFAULT_SNACKBAR_DURATION_SECS, DEFAULT_TOOLTIP_EXIT_DURATION_SECS,
    DEFAULT_TOOLTIP_HOVER_DELAY_SECS, DEFAULT_TOOLTIP_LONG_PRESS_DELAY_SECS,
    DEFAULT_TOOLTIP_SHOW_DURATION_SECS, DismissReason, FAST_OUT_SLOW_IN_CURVE, Md3Dismissed,
    Md3EnterExitCurve, Md3Snackbar, Md3SnackbarAction, Md3SnackbarActionButton,
    Md3SnackbarBehavior, Md3SnackbarBehaviorTag, Md3SnackbarCloseButton,
    Md3SnackbarDismissDirection, Md3SnackbarEntry, Md3SnackbarQueue, Md3SnackbarShown,
    Md3SnackbarTrailingRow, Md3SnackbarTransition, Md3Tooltip, Md3TooltipAction, Md3TooltipContent,
    Md3TooltipFeedbackRequested, Md3TooltipState, Md3TooltipSurface, Md3TooltipTriggerMode,
    Md3TooltipTriggered, Md3TooltipVisibility, SNACKBAR_ACTION_MIN_WIDTH_DP,
    SNACKBAR_ACTION_PAINTED_HEIGHT_DP, SNACKBAR_CLOSE_GLYPH, SNACKBAR_CORNER_RADIUS_DP,
    SNACKBAR_FADE_IN_CURVE, SNACKBAR_FIXED_HORIZONTAL_PADDING_DP,
    SNACKBAR_FLOATING_HORIZONTAL_PADDING_DP, SNACKBAR_FLOATING_INSET_DP, SNACKBAR_HEIGHT_CURVE,
    SNACKBAR_TRANSITION_DURATION_SECS, SNACKBAR_VERTICAL_PADDING_DP, TOOLTIP_BACKGROUND_ALPHA,
    TOOLTIP_DARK_BACKGROUND, TOOLTIP_DESKTOP_FONT_SIZE_SP, TOOLTIP_DESKTOP_HORIZONTAL_PADDING_DP,
    TOOLTIP_DESKTOP_MIN_HEIGHT_DP, TOOLTIP_ENTER_FADE_SECS, TOOLTIP_EXIT_FADE_SECS,
    TOOLTIP_LIGHT_BACKGROUND, TOOLTIP_TOUCH_FONT_SIZE_SP, TOOLTIP_TOUCH_HORIZONTAL_PADDING_DP,
    TOOLTIP_TOUCH_MIN_HEIGHT_DP, TOOLTIP_VERTICAL_PADDING_DP, TOOLTIP_VIEWPORT_MARGIN_DP,
    dismiss_all_tooltips, fast_out_slow_in, resolve_touch_profile, tooltip_portal_main_axis_offset,
};
pub use indicators::{
    CIRCULAR_PROGRESS_SIZE_2024_DP, CIRCULAR_PROGRESS_SIZE_DP, CIRCULAR_PROGRESS_STROKE_DP,
    CIRCULAR_TRACK_PADDING_2024_DP, DEFAULT_BADGE_MAX_COUNT, DEFAULT_TRACK_GAP_DP,
    DEFAULT_TRACK_HEIGHT_DP, FOUR_COLOR_TOKENS, INDETERMINATE_DURATION_SECS, LARGE_BADGE_SIZE_DP,
    LINEAR_TRACK_RADIUS_2024_DP, LOADING_CONTAINER_SIZE_DP, LOADING_GLOBAL_ROTATION_SECS,
    LOADING_INDICATOR_SIZE_DP, LOADING_MORPH_INTERVAL_SECS, MAX_BADGE_LABEL_CHARS,
    MAX_TRACK_HEIGHT_DP, MIN_TRACK_HEIGHT_DP, Md3Badge, Md3BadgeAlignment, Md3BadgePhysicalCorner,
    Md3BadgeState, Md3LoadingIndicator, Md3LoadingIndicatorState, Md3LoadingIndicatorVariant,
    Md3ProgressCircularWaveDot, Md3ProgressEndStop, Md3ProgressIndicator, Md3ProgressKind,
    Md3ProgressShape, Md3ProgressState, Md3ProgressStrokeAlign, SMALL_BADGE_DIAMETER_DP,
    TRACK_GAP_RAMP_THRESHOLD, WAVE_DURATION_SECS, WAVE_HEAD_DOT_DIAMETER_DP,
    WAVE_INDETERMINATE_FILL_DURATION_SECS, badge_count_label, badge_count_label_with_max,
    circular_wave_radius_dp, loading_scale_factor, spawn_circular_wave_dots, truncate_badge_label,
};
pub use refresh::{
    Md3RefreshClipNode, Md3RefreshIndicator, Md3RefreshIndicatorState, Md3RefreshPhase,
    Md3RefreshRequested, Md3RefreshTriggerMode, REFRESH_CANCEL_DURATION_SECS,
    REFRESH_CIRCULAR_ROTATION_SECS, REFRESH_CIRCULAR_SWEEP_DURATION_SECS, REFRESH_DISPLACEMENT_DP,
    REFRESH_DONE_DURATION_SECS, REFRESH_DRAG_CONTAINER_EXTENT_FRACTION,
    REFRESH_DRAG_SIZE_FACTOR_LIMIT, REFRESH_INDICATOR_SIZE_DP, REFRESH_REST_POSITION_VALUE,
    REFRESH_RING_STROKE_DP, REFRESH_SETTLE_DURATION_SECS, REFRESH_SNAP_DURATION_SECS,
    REFRESH_SPIN_SPEED_RAD_PER_SEC,
};

/// Marker resource making [`Md3CommunicationPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct Md3CommunicationRegistered;

/// Registers the Communication category resources and frame systems.
///
/// The plugin is headless-safe: it only needs the ECS world and the optional
/// [`Time`] and [`Md3Theme`] resources. The plugin is idempotent: adding it
/// twice (directly or through [`crate::Md3Plugin`]) registers its systems
/// exactly once.
#[derive(Debug, Default, Clone, Copy)]
pub struct Md3CommunicationPlugin;

impl Plugin for Md3CommunicationPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<Md3CommunicationRegistered>()
        {
            return;
        }
        // Register the progress/loading PostUpdate painters directly here,
        // guarded by `Md3ProgressRuntimeRegistered`, instead of relying on
        // the deferred lazy registration at spawn time (which silently fails
        // when a spawn happens during PostUpdate and freezes indicators).
        // `ensure_progress_runtime` sees the resource and becomes a no-op;
        // it remains a fallback for headless hosts without this plugin.
        let progress_runtime_registered = app
            .world()
            .contains_resource::<Md3ProgressRuntimeRegistered>();
        app.init_resource::<Md3ProgressRuntimeRegistered>();
        if !progress_runtime_registered {
            app.add_systems(
                PostUpdate,
                (
                    sync_progress_wave_nodes_system,
                    sync_circular_wave_dots_system,
                    animate_indeterminate_rings_system,
                    sync_loading_paint_system,
                )
                    .chain()
                    .before(UiSystems::Layout),
            );
        }
        app.init_resource::<Md3TooltipVisibility>();
        app.init_resource::<Md3SnackbarQueue>().add_systems(
            Update,
            (
                (
                    advance_snackbar_queue_system,
                    advance_standalone_snackbar_timers_system,
                    feedback::advance_snackbar_transitions_system,
                    feedback::emit_snackbar_shown_system,
                    feedback::despawn_exited_standalone_snackbars_system,
                )
                    .chain(),
                (
                    advance_progress_indicators_system,
                    sync_progress_fill_nodes_system,
                    sync_progress_ring_nodes_system,
                )
                    .chain(),
                advance_loading_indicators_system,
                (
                    refresh::emit_refresh_requests_system,
                    refresh::advance_refresh_indicators_system,
                    refresh::sync_refresh_indicator_nodes_system,
                )
                    .chain(),
                (
                    drive_tooltip_visibility_system,
                    feedback::emit_tooltip_triggered_system,
                    sync_tooltip_nodes_system,
                )
                    .chain(),
                (
                    banner::advance_banner_transitions_system,
                    banner::sync_banner_transition_nodes_system,
                )
                    .chain(),
                avatar::advance_avatar_transitions_system,
            ),
        );
        // The snackbar node sync runs in `PostUpdate` before layout (not
        // in the `Update` chain above): the foundation dismissible slot
        // sync rewrites the clip-content row in `Update`, and the sync
        // must re-assert the row's in-flow geometry after it and before
        // `UiSystems::Layout` measures the surface (C07-1/C08-1).
        app.add_systems(
            PostUpdate,
            feedback::sync_snackbar_transition_nodes_system.before(UiSystems::Layout),
        );
        app.add_systems(PostUpdate, feedback::sync_snackbar_disabled_action_system);
        app.init_resource::<Md3CommunicationRegistered>();
    }
}

/// Expires the visible snackbar and emits [`Md3Dismissed`] for its entity.
///
/// The queue keeps running without a [`Time`] resource; in that case the
/// elapsed time does not advance, but an already expired entry is still
/// removed. Snackbars without an associated entity are removed silently.
///
/// Flutter creates the dismissal timer only once the entrance animation
/// completes (`material/scaffold.dart:407-412`): when a spawned surface
/// for the front entry exists and is still entering, this frame's delta
/// is not fed to the timer (re-audit F12).
///
/// Queue-only entries without a surface keep the plain timer behaviour.
pub fn advance_snackbar_queue_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    mut queue: ResMut<Md3SnackbarQueue>,
    surfaces: Query<(&Md3SnackbarEntry, &Md3SnackbarTransition)>,
) {
    // Read-only check first: borrowing the queue mutably marks it changed
    // even when no timer runs (empty queue or persistent front entry).
    if !queue.current().is_some_and(Md3SnackbarEntry::has_timer) {
        return;
    }
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let front_entering = queue.current().is_some_and(|front| {
        let mut has_surface = false;
        let mut entered = false;
        for (entry, transition) in surfaces.iter() {
            if entry.id == front.id {
                has_surface = true;
                entered |= transition.enter >= 1.0;
            }
        }
        has_surface && !entered
    });
    if front_entering {
        return;
    }
    // Advance in place through a change-detection bypass, comparing
    // only the front entry's timer snapshot (length + id + elapsed
    // bits): a zero delta leaves it equal and marks nothing, without
    // cloning the queue.
    let before = (
        queue.len(),
        queue
            .current()
            .map(|front| (front.id, front.elapsed_secs.to_bits())),
    );
    let expired = queue.bypass_change_detection().advance_timer(delta_secs);
    let after = (
        queue.len(),
        queue
            .current()
            .map(|front| (front.id, front.elapsed_secs.to_bits())),
    );
    if before != after {
        queue.set_changed();
    }
    if let Some(entry) = expired
        && let Some(entity) = entry.entity
    {
        commands.trigger(Md3Dismissed {
            entity,
            reason: DismissReason::Programmatic,
        });
    }
}

/// Expires non-persistent standalone snackbars after their visible duration.
///
/// The queue resource timer ([`advance_snackbar_queue_system`]) only
/// covers entries pushed onto [`Md3SnackbarQueue`]. A surface spawned
/// directly through [`Md3Snackbar::spawn`] carries its own
/// [`Md3SnackbarEntry`] but previously had no timer, so a close-only bar
/// (`persist == false`, default 4 s) stayed forever (C07-2).
///
/// This system mirrors the queue expiry for standalone surfaces only:
///
/// * the timer starts once the entrance completed (`enter >= 1.0`), like
///   Flutter creating the dismissal timer on animation completion
///   (`material/scaffold.dart:407-412`) and like the queue system's
///   entering gate;
/// * [`Md3SnackbarEntry::advance`] owns the persist/duration rules, so
///   persistent bars (e.g. action bars by default) and duration-less bars
///   never expire;
/// * on expiry it triggers [`Md3Dismissed`] with
///   [`DismissReason::Programmatic`] on the entry's associated entity,
///   falling back to the surface itself;
/// * a plain standalone surface that receives the dismissal reaches
///   `on_snackbar_self_dismissed`, which starts the exit and arms the
///   standalone teardown, so the despawn system removes it once the exit
///   completes.
///
/// Queued/messenger surfaces never carry the standalone marker (the
/// messenger sync owns them, including their queue timer), so they are
/// untouched and cannot double-expire.
///
/// Surfaces already exiting are skipped: their exit was started by a
/// dismissal (swipe, close, action, or expiry) and owns the teardown from
/// there.
pub fn advance_standalone_snackbar_timers_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    mut surfaces: Query<
        (Entity, &mut Md3SnackbarEntry, &Md3SnackbarTransition),
        With<feedback::Md3StandaloneSnackbar>,
    >,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    for (entity, mut entry, transition) in &mut surfaces {
        if transition.exiting || transition.enter < 1.0 || !entry.has_timer() {
            continue;
        }
        // The timer only moves `elapsed_secs`: advance through a
        // bypass and compare just its bits, so a zero delta marks
        // nothing without cloning the (string-carrying) entry.
        let before_bits = entry.elapsed_secs.to_bits();
        let expired = entry.bypass_change_detection().advance(delta_secs);
        if entry.elapsed_secs.to_bits() != before_bits {
            entry.set_changed();
        }
        if expired {
            let target = entry.entity.unwrap_or(entity);
            commands.trigger(Md3Dismissed {
                entity: target,
                reason: DismissReason::Programmatic,
            });
        }
    }
}

/// Advances every [`Md3ProgressState`] by the frame delta.
///
/// The system reads Reduced Motion from [`Md3Theme`] and freezes the animation
/// when it is enabled. Missing [`Time`] or [`Md3Theme`] resources are tolerated
/// so the system can run in headless tests. `advance` only moves the
/// four phase clocks, so the system snapshots just those `Copy` fields
/// around a bypassed advance and marks changed only when one moved: a
/// determinate (or reduced-motion frozen) indicator at rest stays
/// silent without cloning the state (its semantics strings included).
pub fn advance_progress_indicators_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut indicators: Query<&mut Md3ProgressState>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    for mut indicator in &mut indicators {
        let before = (
            indicator.phase.to_bits(),
            indicator.wave_phase.to_bits(),
            indicator.circular_phase.to_bits(),
            indicator.circular_rotation.to_bits(),
        );
        indicator
            .bypass_change_detection()
            .advance(delta_secs, reduced_motion);
        let after = (
            indicator.phase.to_bits(),
            indicator.wave_phase.to_bits(),
            indicator.circular_phase.to_bits(),
            indicator.circular_rotation.to_bits(),
        );
        if before != after {
            indicator.set_changed();
        }
    }
}

/// Advances every [`Md3LoadingIndicatorState`] morph/rotation clock.
///
/// Reduced Motion resets the clocks to the first shape. Missing
/// [`Time`] or [`Md3Theme`] resources are tolerated. The advance runs
/// on a copy with `set_if_neq`, so paused or reduced-motion indicators
/// at rest mark nothing changed.
pub fn advance_loading_indicators_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut indicators: Query<&mut Md3LoadingIndicatorState>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    for mut indicator in &mut indicators {
        let current: &Md3LoadingIndicatorState = &indicator;
        let mut next = current.clone();
        next.advance(delta_secs, reduced_motion);
        indicator.set_if_neq(next);
    }
}

/// Writes every [`Md3ProgressState`] onto its spawned linear fill nodes.
///
/// A determinate indicator drives one fill from `0` to `value`. An
/// indeterminate indicator owns two staggered bars whose head/tail endpoints
/// follow Flutter's `_kIndeterminateLinearDuration = 1800 ms` curves
/// (`progress_indicator.dart:187-208`).
///
/// Reduced Motion freezes the state phase at its representative quarter
/// cycle, so the same mapping paints a stable snapshot instead of spinning.
///
/// Under an RTL theme the painted segment mirrors to the trailing(start)
/// edge — the runtime counterpart of the spawn-time mirror — and the linear
/// stop dot follows the direction, flush with the trailing edge.
///
/// Gapped post-2023 indicators additionally repaint their track segment
/// children (`linear_track_segment_insets`) from the same state.
fn sync_progress_fill_nodes_system(
    theme: Option<Res<Md3Theme>>,
    mut fills: Query<
        (&ChildOf, &Md3ProgressFillNode, &mut Node),
        (
            bevy::ecs::query::Without<Md3ProgressEndStopNode>,
            bevy::ecs::query::Without<Md3ProgressTrackSegmentNode>,
        ),
    >,
    mut stops: Query<
        (&ChildOf, &Md3ProgressEndStopNode, &mut Node),
        (
            bevy::ecs::query::Without<Md3ProgressFillNode>,
            bevy::ecs::query::Without<Md3ProgressTrackSegmentNode>,
        ),
    >,
    mut segments: Query<
        (&ChildOf, &Md3ProgressTrackSegmentNode, &mut Node),
        (
            bevy::ecs::query::Without<Md3ProgressFillNode>,
            bevy::ecs::query::Without<Md3ProgressEndStopNode>,
        ),
    >,
    states: Query<&Md3ProgressState>,
    mut metas: Query<&mut Md3A11yMeta>,
) {
    let rtl = theme.as_ref().is_some_and(|theme| theme.direction.is_rtl());
    for (child, _stop_marker, mut node) in &mut stops {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        if !matches!(state.shape, Md3ProgressShape::Linear) {
            continue;
        }
        // Flush with the trailing edge: the gap never insets the stop dot
        // (`drawStopIndicator`, `progress_indicator.dart:238-248`).
        let (left, right) = if rtl {
            (Val::Px(0.0), Val::Auto)
        } else {
            (Val::Auto, Val::Px(0.0))
        };
        if node.left != left {
            node.left = left;
        }
        if node.right != right {
            node.right = right;
        }
    }
    for (child, segment, mut node) in &mut segments {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        if !matches!(state.shape, Md3ProgressShape::Linear) {
            continue;
        }
        let (left, right, margin) = linear_track_segment_insets(state, segment.segment, rtl);
        if node.left != left {
            node.left = left;
        }
        if node.right != right {
            node.right = right;
        }
        if node.margin != margin {
            node.margin = margin;
        }
    }
    for (child, fill, mut node) in &mut fills {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        let (left, width) = progress_fill_segment(state, fill.bar);
        let (left, width) = mirror_progress_segment(left, width, rtl);
        let left = Val::Percent(left);
        let width = Val::Percent(width);
        if node.left != left {
            node.left = left;
        }
        if node.width != width {
            node.width = width;
        }
        // Keep the accessibility role/range in step with `set_value` /
        // `set_indeterminate`: spawn seeds both once, the core a11y sync
        // only reads them. Flutter publishes determinates as progress
        // bars and indeterminates as loading spinners
        // (`progress_indicator.dart:146-161`). An explicit semantics value
        // string stands without a numeric range (spawn takes the same
        // branch), but the role still follows the mode.
        if let Ok(mut meta) = metas.get_mut(child.parent()) {
            let role = if state.is_indeterminate() {
                Md3A11yRole::LoadingSpinner
            } else {
                Md3A11yRole::ProgressBar
            };
            if meta.role != role {
                meta.role = role;
            }
        }
        if state.semantics_value.is_none()
            && let Ok(mut meta) = metas.get_mut(child.parent())
        {
            if let Some(value) = state.value() {
                // Flutter rounds the percentage it publishes
                // (`progress_indicator.dart:146-160`).
                let numeric = f64::from(value * 100.0).round();
                if meta.numeric_value != Some(numeric) {
                    meta.numeric_value = Some(numeric);
                }
                if meta.numeric_min != Some(0.0) {
                    meta.numeric_min = Some(0.0);
                }
                if meta.numeric_max != Some(100.0) {
                    meta.numeric_max = Some(100.0);
                }
            } else {
                if meta.numeric_value.is_some() {
                    meta.numeric_value = None;
                }
                if meta.numeric_min.is_some() {
                    meta.numeric_min = None;
                }
                if meta.numeric_max.is_some() {
                    meta.numeric_max = None;
                }
            }
        }
    }
}

/// Rewrites the painted arc of every spawned circular progress ring.
///
/// Indeterminate rings keep the documented three-quarter border arc, which
/// the `PostUpdate` indeterminate painter clears again before layout; their
/// arc layer is painted by that painter, not here.
///
/// Determinate rings rewrite their continuous arc layer so the painted
/// sweep follows the real value instead of the old quarter-turn
/// approximation, and their track layer paints the inactive track past
/// the value.
///
/// The markers are internal to
/// [`Md3ProgressIndicator::spawn`](indicators::Md3ProgressIndicator::spawn), so
/// custom rings (such as the gallery's wavy dot rings) are untouched.
///
/// The ring's accessibility role/range follows determinate↔indeterminate
/// transitions like the linear fill painter's.
fn sync_progress_ring_nodes_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut rings: Query<
        (
            Entity,
            &Md3ProgressState,
            &mut Node,
            &mut BorderColor,
            Option<&ThemeBorderColor>,
        ),
        With<Md3ProgressRingNode>,
    >,
    states: Query<&Md3ProgressState>,
    mut arc_layers: Query<
        (
            &ChildOf,
            &Md3ProgressArcLayer,
            &mut Md3CircularArcPaint,
            &mut Node,
        ),
        bevy::ecs::query::Without<Md3ProgressRingNode>,
    >,
    mut track_layers: Query<
        (
            &ChildOf,
            &Md3ProgressTrackLayer,
            &mut Md3CircularArcPaint,
            &mut Node,
        ),
        (
            bevy::ecs::query::Without<Md3ProgressArcLayer>,
            bevy::ecs::query::Without<Md3ProgressRingNode>,
        ),
    >,
    mut metas: Query<&mut Md3A11yMeta>,
) {
    for (entity, state, mut node, mut border_color, theme_border) in &mut rings {
        let border = if state.is_indeterminate() {
            circular_arc_border_with_stroke(
                state.circular_sweep_radians(),
                state.effective_stroke_width_dp(),
            )
        } else {
            UiRect::all(Val::Px(0.0))
        };
        if node.border != border {
            node.border = border;
        }
        // The four-colour spinner walks its indeterminate arc through the
        // palette each quarter cycle. Determinate rings keep their tick colour
        // and painter markers, so only the indeterminate ring is repainted. An
        // explicit colour override is applied here as well so a runtime override
        // is not overwritten by the cycle.
        let dynamic_paint = state.four_color_active() || state.color_override.is_some();
        // The theme system writes every themed border each frame, which would
        // clobber the dynamic paint. Keep the binding off while the cycle or an
        // override owns the colour, and restore it when they stop.
        if dynamic_paint && theme_border.is_some() {
            commands.entity(entity).remove::<ThemeBorderColor>();
        } else if !dynamic_paint && theme_border.is_none() && state.is_indeterminate() {
            // Only the indeterminate ring binds the primary role; determinate
            // rings paint their arc through the arc layer instead.
            commands
                .entity(entity)
                .try_insert(ThemeBorderColor::new(state.indicator_paint_token()));
        }
        if let Some(theme) = theme.as_ref()
            && dynamic_paint
        {
            let next = BorderColor::all(state.indicator_paint_color(&theme.color_scheme()));
            if *border_color != next {
                *border_color = next;
            }
        }
        if let Ok(mut meta) = metas.get_mut(entity) {
            sync_ring_a11y_meta(&mut meta, state);
        }
    }

    for (child, _layer, mut paint, mut node) in &mut arc_layers {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        if state.is_indeterminate() {
            // The PostUpdate indeterminate painter owns this layer.
            // Overwriting it here (a determinate lookup sees no value)
            // would erase the whole arc on every frame the painter has
            // not run yet.
            continue;
        }
        // The post-2023 track gap shortens the arc at its end
        // (`circular_visible_fraction`); caps follow Flutter (butt in the
        // 2023 style, round post-2023).
        let cap_mode = if state.year2023 {
            Md3ArcCapMode::Butt
        } else {
            Md3ArcCapMode::Round
        };
        let sweep = state
            .circular_visible_fraction()
            .map_or(0.0, |fraction| fraction * std::f32::consts::TAU);
        let expected = progress_arc_paint(
            state,
            0.0,
            sweep,
            cap_mode,
            state.indicator_paint_token(),
            state.color_override,
        );
        apply_arc_layer_paint(state, &mut paint, &mut node, expected);
    }

    for (child, _layer, mut paint, mut node) in &mut track_layers {
        let Ok(state) = states.get(child.parent()) else {
            continue;
        };
        // The inactive track paints only past the value (the gap span
        // between the shortened arc end and the value stays unpainted);
        // an inactive track collapses to a zero sweep; indeterminate
        // rings never paint a track.
        let value = state.value().unwrap_or(0.0);
        let sweep = if state.circular_track_active() {
            f32::mul_add(value, -std::f32::consts::TAU, std::f32::consts::TAU)
        } else {
            0.0
        };
        let expected = progress_arc_paint(
            state,
            value * std::f32::consts::TAU,
            sweep,
            Md3ArcCapMode::Butt,
            state.track_paint_token(),
            state.track_color_override,
        );
        apply_arc_layer_paint(state, &mut paint, &mut node, expected);
    }
}

/// Writes one arc layer's paint and node geometry when the expected
/// paint differs, so a settled ring causes no per-frame writes.
fn apply_arc_layer_paint(
    state: &Md3ProgressState,
    paint: &mut Md3CircularArcPaint,
    node: &mut Node,
    expected: Md3CircularArcPaint,
) {
    if *paint == expected {
        return;
    }
    *paint = expected;
    let centre = Vec2::splat(
        state
            .effective_size_dp()
            .mul_add(0.5, state.effective_circular_track_padding_dp()),
    );
    sync_progress_arc_layer_node(node, centre, paint);
}

/// Syncs one ring's accessibility role/range with its mode, like the
/// linear fill painter's (an explicit semantics value keeps its string;
/// the role still follows determinate↔indeterminate transitions).
fn sync_ring_a11y_meta(meta: &mut Md3A11yMeta, state: &Md3ProgressState) {
    let role = if state.is_indeterminate() {
        Md3A11yRole::LoadingSpinner
    } else {
        Md3A11yRole::ProgressBar
    };
    if meta.role != role {
        meta.role = role;
    }
    if state.semantics_value.is_some() {
        return;
    }
    let range = state.value().map(|value| f64::from(value * 100.0).round());
    if meta.numeric_value != range {
        meta.numeric_value = range;
    }
    let (min, max) = if range.is_some() {
        (Some(0.0), Some(100.0))
    } else {
        (None, None)
    };
    if meta.numeric_min != min {
        meta.numeric_min = min;
    }
    if meta.numeric_max != max {
        meta.numeric_max = max;
    }
}

/// Resolves the `(hovered, pressed)` flags driving one tooltip.
///
/// A rich tooltip surface is itself pickable, and its action buttons are
/// pickable children: Bevy's descendant-inclusive [`Hovered`] marker keeps
/// the surface hovered while the pointer is over either the card or an
/// action button (the blocking button leaves the surface's own
/// [`PickingInteraction`] at `None`).
///
/// A spawned [`Md3TooltipSurface`] also resolves the hover of its direct
/// parent trigger, because plain tooltip surfaces are spawned hidden and
/// `Pickable::IGNORE` and never receive picking themselves.
///
/// The lookup deliberately stops at the owning trigger: walking further up to
/// page/scroll ancestors made every tooltip treat a pointer anywhere in the
/// page as hovering its trigger, showing a tooltip at rest and latching the
/// other tooltips as displaced.
fn tooltip_hover_flags(
    entity: Entity,
    is_spawned_surface: bool,
    descendant_hovered: bool,
    own_picking: Option<&PickingInteraction>,
    own_interaction: Option<&Md3InteractionState>,
    pickings: &Query<&PickingInteraction>,
    interactions: &Query<&Md3InteractionState>,
    parents: &Query<&ChildOf>,
) -> (bool, bool) {
    let resolve = |descendant_hovered: bool,
                   picking: Option<PickingInteraction>,
                   interaction: Option<&Md3InteractionState>|
     -> Option<(bool, bool)> {
        let hovered = descendant_hovered
            || picking.is_some_and(|picking| !matches!(picking, PickingInteraction::None))
            || interaction.is_some_and(|state| state.hovered || state.pressed);
        if !hovered {
            return None;
        }
        let pressed = picking.is_some_and(|picking| matches!(picking, PickingInteraction::Pressed))
            || interaction.is_some_and(|state| state.pressed);
        Some((true, pressed))
    };
    if let Some(flags) = resolve(descendant_hovered, own_picking.copied(), own_interaction) {
        return flags;
    }
    if !is_spawned_surface {
        return (false, false);
    }
    let Some(trigger) = parents.get(entity).ok().map(ChildOf::parent) else {
        return (false, false);
    };
    let picking = pickings.get(trigger).ok().copied();
    let interaction = interactions.get(trigger).ok();
    resolve(false, picking, interaction).unwrap_or((false, false))
}

/// Drives [`Md3TooltipState`] from the ECS picking interaction.
///
/// Mirrors Flutter's `RawTooltip` input handling
/// (`widgets/raw_tooltip.dart:768-812`): a hovered target accumulates the
/// hover delay, a press accumulates the 500 ms long-press delay
/// (`gestures/constants.dart:29`), and leaving the target hides the tooltip.
///
/// Hover and press flags are resolved per frame (see `tooltip_hover_flags`)
/// rather than gated on `PickingInteraction` change detection on the state
/// entity itself: a state whose component is only inserted by picking after
/// spawn, or whose hover is published on the trigger parent / through
/// `Md3InteractionState`, must not miss its enter edge and stay hidden
/// forever.
///
/// Hover edges only: re-beginning hover on every frame (e.g. Pressed ->
/// Hovered on release) would clear the tap-to-dismiss latch and instantly
/// re-show the tooltip while the pointer is still over the target. Flutter
/// keeps the dismissal until the pointer actually leaves.
///
/// Only one tooltip is visible at a time: a tooltip that shows dismisses the
/// others (latched until their pointer leaves), and moving straight from one
/// tooltip to the next bypasses the hover delay
/// (`raw_tooltip.dart:790-798`).
///
/// Timers are not animations; only the enter and exit fade snaps to its end
/// state under Reduced Motion.
///
/// A touch release keeps a shown tooltip visible for its
/// `show_duration_secs` (`touchDelay`) before the exit fade, and a hovered
/// tooltip never auto-hides; when the press-release and hover-leave edges
/// land on the same frame the release owns the hide so the touch hold can
/// start.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive drive pass: hover/press edges, fade and touch hold per tooltip"
)]
fn drive_tooltip_visibility_system(
    mut commands: Commands,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    visibility: Option<Res<Md3TooltipVisibility>>,
    mut tooltips: Query<(
        Entity,
        &mut Md3TooltipState,
        Option<&PickingInteraction>,
        Option<&Md3InteractionState>,
        Has<Md3TooltipSurface>,
        Option<&Hovered>,
    )>,
    pickings: Query<&PickingInteraction>,
    interactions: Query<&Md3InteractionState>,
    parents: Query<&ChildOf>,
    mut previously_hovered: Local<HashMap<Entity, bool>>,
    mut previously_pressed: Local<HashMap<Entity, bool>>,
    mut seen: Local<std::collections::HashSet<Entity>>,
    mut just_shown: Local<Vec<Entity>>,
    mut visible_now: Local<Vec<Entity>>,
    mut any_visible_before: Local<bool>,
) {
    let delta_secs = time.as_ref().map_or(0.0, |time| time.delta_secs());
    let reduced_motion = theme.as_ref().is_some_and(|theme| theme.reduced_motion);
    // Flutter's `TooltipVisibility` (`material/tooltip_visibility.dart:44-48`)
    // defaults to visible when no scope encloses the tooltip; a missing
    // resource (standalone registration without the communication plugin)
    // therefore allows every tooltip.
    let visibility_allowed = visibility.as_ref().is_none_or(|flag| flag.0);
    let switch_bypass = *any_visible_before;
    seen.clear();
    just_shown.clear();
    visible_now.clear();
    for (entity, mut tooltip_mut, picking, interaction, is_spawned_surface, hovered_marker) in
        &mut tooltips
    {
        // Work through a change-detection bypass and only mark the state
        // changed when a field actually moved this frame, so a resting
        // tooltip (hidden, or shown and held) stays silent. The snapshot
        // covers only the `Copy` fields this drive can mutate (timers,
        // fade, visibility flags), so a resting tooltip allocates
        // nothing — no clone of the content strings or action list.
        let snapshot = |state: &Md3TooltipState| {
            (
                state.visible,
                state.fade.to_bits(),
                state.fade_progress.to_bits(),
                state.hover_elapsed_secs.to_bits(),
                state.long_press_elapsed_secs.to_bits(),
                state.visible_elapsed_secs.to_bits(),
                state.exit_pending_secs.to_bits(),
                state.hover_dismissed,
                state.touch_hold,
            )
        };
        let before = snapshot(&tooltip_mut);
        let tooltip = tooltip_mut.bypass_change_detection();
        seen.insert(entity);
        let was_visible = tooltip.is_visible();
        let (hovered, pressed) = tooltip_hover_flags(
            entity,
            is_spawned_surface,
            hovered_marker.is_some_and(Hovered::get),
            picking,
            interaction,
            &pickings,
            &interactions,
            &parents,
        );
        let was_hovered = previously_hovered.get(&entity).copied().unwrap_or(false);
        let was_pressed = previously_pressed.get(&entity).copied().unwrap_or(false);
        let hover_entered = hovered && !was_hovered;
        let press_released = !pressed && was_pressed;
        if hover_entered {
            tooltip.begin_hover();
            // Moving straight from a visible tooltip to the next one shows
            // it without waiting out its hover delay
            // (`raw_tooltip.dart:797` schedules the show with zero delay when
            // other tooltips were dismissed).
            if switch_bypass && !tooltip.hover_dismissed {
                tooltip.hover_elapsed_secs = tooltip.hover_delay_secs;
            }
        } else if !hovered && was_hovered && !press_released {
            // Hover leave hides the tooltip. A simultaneous press release
            // owns the hide instead (below), so the touch hold starts from
            // a still-visible tooltip rather than after `end_hover` hid it.
            tooltip.end_hover();
        }
        if pressed && !was_pressed {
            tooltip.begin_long_press();
        } else if press_released && !hovered {
            tooltip.end_long_press();
            // A touch release ends the tap-to-dismiss latch: the next tap is
            // a fresh gesture and may show the tooltip again. A release while
            // still hovered keeps the latch until the pointer leaves.
            tooltip.hover_dismissed = false;
        }
        previously_hovered.insert(entity, hovered);
        previously_pressed.insert(entity, pressed);
        if !visibility_allowed {
            // `TooltipVisibility(false)` visually disables the tooltip:
            // hover/tap/long-press shows are suppressed and an already
            // visible tooltip is soft-hidden (exit fade still plays) while
            // semantics stay mounted (`material/tooltip_visibility.dart:21-26`).
            if tooltip.is_visible() {
                tooltip.end_hover();
            }
            tooltip.advance_fade(delta_secs, reduced_motion);
            if snapshot(tooltip) != before {
                tooltip_mut.set_changed();
            }
            continue;
        }
        // A press is the touch long-press path; it must not consume the hover
        // timer, otherwise a zero-delay tooltip would show at once on touch.
        // Hover runs for every trigger mode including Manual: Flutter's
        // `triggerMode` governs only the touch recognizers, and manual mode
        // "will not prevent the tooltip from showing when the mouse cursor
        // hovers over it" (`widgets/raw_tooltip.dart:352-358,700-702`).
        if hovered && !pressed {
            let _ = tooltip.advance_hover(delta_secs);
        }
        let was_visible_before_press = tooltip.is_visible();
        match tooltip.trigger_mode {
            // Flutter's tap mode shows the tooltip on a tap instead of
            // waiting for the long-press timeout. A tap on a visible tooltip
            // dismissed it in `begin_long_press` (latched via
            // `hover_dismissed`), so do not immediately show it again.
            Md3TooltipTriggerMode::Tap if pressed && !tooltip.hover_dismissed => tooltip.show(),
            Md3TooltipTriggerMode::LongPress if pressed => {
                let _ = tooltip.advance_long_press(delta_secs);
            }
            _ => {}
        }
        // `enableFeedback` requests platform feedback only when a tap or
        // long press creates the tooltip (`Feedback.forTap` /
        // `Feedback.forLongPress`, `widgets/raw_tooltip.dart:736-760`);
        // hover shows and manual `show()` calls stay silent.
        if pressed
            && !was_visible_before_press
            && tooltip.is_visible()
            && tooltip.enable_feedback
            && matches!(
                tooltip.trigger_mode,
                Md3TooltipTriggerMode::Tap | Md3TooltipTriggerMode::LongPress
            )
        {
            commands.trigger(Md3TooltipFeedbackRequested { entity });
        }
        // The touch hold counts every frame while it runs (Flutter's
        // `touchDelay` timer after press-up); outside a hold this no-ops.
        let _ = tooltip.advance_touch_hold(delta_secs);
        tooltip.advance_fade(delta_secs, reduced_motion);
        if tooltip.is_visible() {
            visible_now.push(entity);
            if !was_visible {
                just_shown.push(entity);
            }
        }
        if snapshot(tooltip) != before {
            tooltip_mut.set_changed();
        }
    }
    // One tooltip at a time (Flutter `RawTooltip._handleMouseEnter` dismisses
    // the other opened tooltips): the tooltip that just showed wins; any
    // other visible tooltip is dismissed and latched so it cannot re-show
    // while its pointer is still over the target.
    if visible_now.len() > 1 {
        let keeper = just_shown
            .last()
            .copied()
            .or_else(|| visible_now.first().copied());
        for entity in visible_now.iter().copied() {
            if Some(entity) != keeper
                && let Ok((_, mut tooltip, _, _, _, _)) = tooltips.get_mut(entity)
            {
                tooltip.end_hover();
                tooltip.hover_dismissed = true;
            }
        }
    }
    *any_visible_before = tooltips
        .iter()
        .any(|(_, tooltip, _, _, _, _)| tooltip.is_visible());
    previously_hovered.retain(|entity, _| seen.contains(entity));
    previously_pressed.retain(|entity, _| seen.contains(entity));
}

/// Keeps one surface's [`OverlayFlipToFit`] marker in step with its tooltip
/// state.
///
/// Inserts it (with the effective margin) when flipping is on, rewrites its
/// margin when [`Md3TooltipState::margin_dp`] changes, and removes it when
/// flipping is off. Extracted from `sync_tooltip_nodes_system` to keep that
/// system within the line limit.
#[allow(
    clippy::too_many_arguments,
    reason = "system-shaped helper mirroring the sync system's own parameters"
)]
fn sync_tooltip_flip_marker(
    commands: &mut Commands,
    entity: Entity,
    flip_to_fit: bool,
    effective_margin: f32,
    flips: &mut Query<&mut OverlayFlipToFit>,
) {
    match flips.get_mut(entity) {
        Ok(mut flip) => {
            if flip_to_fit {
                if (flip.margin - effective_margin).abs() > f32::EPSILON {
                    flip.margin = effective_margin;
                }
            } else {
                commands.entity(entity).remove::<OverlayFlipToFit>();
            }
        }
        Err(_) => {
            if flip_to_fit {
                commands
                    .entity(entity)
                    .insert(OverlayFlipToFit::new(effective_margin));
            }
        }
    }
}

/// Mirrors [`Md3TooltipState`] onto the painted tooltip surface.
///
/// The surface stays mounted while [`Md3TooltipState::fade`] drains after an
/// `end_hover`, then becomes `Visibility::Hidden`. `UiOpacity` is propagated by
/// `bevy_ui_foundation` so the surface, its text, and its actions fade as one
/// layer, matching Flutter's `Tooltip` fade transition.
///
/// Plain bubbles are additionally repainted with Flutter's default decoration
/// colour ([`Md3TooltipState::plain_background_color`], grey 700 / white at
/// `0.9` alpha).
///
/// The paint is written onto the bubble's background *and* its
/// opacity-propagation base colour every frame the brightness requires, so
/// the translucent colour survives both theme sync (which would otherwise
/// restore the opaque `inverseSurface` token the action bubbles bind) and
/// `UiOpacity` propagation (which derives the painted alpha from the base).
/// The written colours are sRGB-matched against the scheme surface (see
/// `matched_tooltip_paint`), because Bevy blends in linear space where
/// Flutter blends in sRGB.
///
/// An explicit `background_color_override` replaces the default paint on
/// either variant. Rich surfaces without an override keep their
/// `SurfaceContainer` binding untouched.
#[allow(
    clippy::too_many_lines,
    reason = "one cohesive sync pass over surfaces, portal placements and bubble paints"
)]
fn sync_tooltip_nodes_system(
    mut commands: Commands,
    theme: Option<Res<Md3Theme>>,
    mut surfaces: Query<(
        Entity,
        &Md3TooltipSurface,
        &mut Visibility,
        &mut UiOpacity,
        &mut Node,
        Option<&Md3TooltipState>,
        Option<&ChildOf>,
    )>,
    states: Query<&Md3TooltipState>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    mut backgrounds: Query<(&mut BackgroundColor, Option<&mut BaseBackgroundColor>)>,
    mut portals: Query<&mut OverlayPortal>,
    mut flips: Query<&mut OverlayFlipToFit>,
    computed_nodes: Query<&ComputedNode>,
    mut text_colors: Query<(&mut TextColor, Option<&mut BaseTextColor>)>,
) {
    // `(bubble entity, painted base colour, effective fade, backdrop)`
    // collected while the surface query is borrowed and applied afterwards.
    // The backdrop is the scheme surface a tooltip sits on in a plain
    // scaffold, against which the bubble paint is sRGB-matched below.
    let backdrop = theme.as_ref().map(|theme| theme.color_scheme().surface);
    // Plain message colour without a token override (Flutter's
    // white/black default): repainted onto the message text when the
    // brightness flips, like the bubble fill below.
    let plain_text_color = theme
        .as_ref()
        .map(|theme| Md3TooltipState::text_color(&theme.color_scheme()));
    let mut text_repaints: Vec<Entity> = Vec::new();
    let mut repaints: Vec<(Entity, bevy::color::Color, f32, Option<bevy::color::Color>)> =
        Vec::new();
    for (entity, _, mut visibility, mut opacity, _node, own_state, parent) in &mut surfaces {
        // Surfaces spawned as trigger bubbles (action tooltips) carry no
        // state of their own: resolve the nearest ancestor's tooltip state.
        let mut resolved = own_state;
        if resolved.is_none() {
            let mut current = parent.map(ChildOf::parent);
            for _ in 0..8 {
                let Some(ancestor) = current else { break };
                if let Ok(state) = states.get(ancestor) {
                    resolved = Some(state);
                    break;
                }
                current = parents.get(ancestor).ok().map(ChildOf::parent);
            }
        }
        let Some(state) = resolved else {
            continue;
        };
        let next_visibility = if state.is_painted() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next_visibility {
            *visibility = next_visibility;
        }
        if (opacity.0 - state.fade).abs() > f32::EPSILON {
            opacity.0 = state.fade;
        }
        {
            // `Md3Tooltip::spawn` surfaces and action-tooltip holders are
            // `OverlayPortal`s anchored to their parent trigger; keep the
            // portal placement (side, centre alignment, gap) and flip
            // marker in step with runtime
            // `prefer_below`/`vertical_offset_dp`/`flip_to_fit` writes. The
            // foundation portal system turns the placement into absolute
            // `left`/`top`, flipping and clamping inside the viewport
            // (Flutter's `positionDependentBox`, margin 10 dp, flipping
            // above when below does not fit). Surfaces without a portal
            // (host-built in-flow previews) keep their authored position.
            let anchor_entity = parent.map(ChildOf::parent);
            // Flutter measures `verticalOffset` from the trigger centre
            // (`positionDependentBox`, target = childSize.center), while
            // the portal placement measures from the anchor edge: convert
            // with the anchor's laid-out height. Before layout resolves
            // (height 0) the plain edge gap stands.
            let anchor_height = anchor_entity
                .and_then(|anchor| computed_nodes.get(anchor).ok())
                .map_or(0.0, |computed| {
                    positive_or(computed.size().y * computed.inverse_scale_factor, 0.0)
                });
            let main_axis_offset = tooltip_portal_main_axis_offset(
                state.prefer_below,
                state.vertical_offset_dp,
                anchor_height,
            );
            let desired = OverlayAnchorPlacement::new()
                .side(if state.prefer_below {
                    AnchorSide::Below
                } else {
                    AnchorSide::Above
                })
                .align(AnchorAlign::Center)
                .offset(Vec2::new(0.0, main_axis_offset));
            let mut is_portal = false;
            if let Ok(mut portal) = portals.get_mut(entity) {
                is_portal = true;
                if portal.anchor != anchor_entity {
                    portal.anchor = anchor_entity;
                }
                if portal.anchor_placement != Some(desired) {
                    portal.anchor_placement = Some(desired);
                }
            }
            if is_portal {
                sync_tooltip_flip_marker(
                    &mut commands,
                    entity,
                    state.flip_to_fit,
                    state.effective_flip_margin_dp(),
                    &mut flips,
                );
            }
            if !state.is_rich() && state.text_token_override.is_none() && plain_text_color.is_some()
            {
                if own_state.is_some() {
                    // `Md3Tooltip::spawn` surface: the text is a direct child.
                    if let Ok(text_children) = children.get(entity) {
                        for &child in text_children {
                            text_repaints.push(child);
                        }
                    }
                } else if let Ok(bubble_children) = children.get(entity) {
                    // Action-tooltip holder (issue #367): the state lives on
                    // the trigger root and the bubble's text sits one level
                    // deeper (holder -> bubble -> text), so the white/black
                    // default needs the same brightness repaint there.
                    for &bubble in bubble_children {
                        if let Ok(text_children) = children.get(bubble) {
                            for &child in text_children {
                                text_repaints.push(child);
                            }
                        }
                    }
                }
            }
        }
        // Rich surfaces keep their token binding unless a background
        // override owns the paint; plain surfaces repaint the Flutter
        // default decoration (or the override) every frame.
        if state.is_rich() && state.background_color_override.is_none() {
            continue;
        }
        let paint = match (state.background_color_override, theme.as_ref()) {
            (Some(override_color), _) => override_color,
            (None, Some(theme)) => Md3TooltipState::plain_background_color(&theme.color_scheme()),
            (None, None) => continue,
        };
        if own_state.is_some() {
            // `Md3Tooltip::spawn` plain surface: the surface itself is the
            // bubble; its own UiOpacity carries the fade.
            repaints.push((entity, paint, state.fade, backdrop));
        } else if let Ok(bubble_children) = children.get(entity) {
            // Action-tooltip holder: repaint its painted bubble child(ren).
            // The holder's UiOpacity carries the fade into the bubble.
            for &child in bubble_children {
                repaints.push((child, paint, state.fade, backdrop));
            }
        }
    }
    for (target, paint, fade, backdrop) in repaints {
        // Solve the paint against the backdrop when one is known: Bevy
        // blends in linear space, Flutter in sRGB, so the nominal
        // `paint.alpha() * fade` fill paints visibly paler than Flutter's
        // result (measured (125,123,125) against (112,112,112) for the
        // grey-700 bubble at fade 1). The base carries the solved fill
        // colour with its alpha pre-divided by the fade, so a later
        // opacity-propagation pass (`base_alpha * fade`) re-derives the
        // same matched fill.
        let (base_paint, next) = backdrop.map_or_else(
            || (paint, paint.with_alpha(paint.alpha() * fade)),
            |backdrop| matched_tooltip_paint(paint, backdrop, fade),
        );
        // Write the authored base in place when present: a deferred insert
        // would land after opacity propagation has already re-derived the
        // fill from the stale base (dark-mode switch would paint one frame
        // of the old brightness).
        let mut needs_insert = false;
        if let Ok((mut fill, base)) = backgrounds.get_mut(target) {
            match base {
                Some(mut base) => {
                    if base.0 != base_paint {
                        base.0 = base_paint;
                    }
                }
                None => needs_insert = true,
            }
            if fill.0 != next {
                fill.0 = next;
            }
        } else {
            continue;
        }
        if needs_insert {
            commands
                .entity(target)
                .insert(BaseBackgroundColor(base_paint));
        }
    }
    if let Some(desired) = plain_text_color {
        for target in text_repaints {
            let mut needs_insert = false;
            if let Ok((mut text_color, base)) = text_colors.get_mut(target) {
                if text_color.0 != desired {
                    text_color.0 = desired;
                }
                match base {
                    Some(mut base) => {
                        if base.0 != desired {
                            base.0 = desired;
                        }
                    }
                    None => needs_insert = true,
                }
            } else {
                continue;
            }
            if needs_insert {
                commands.entity(target).insert(BaseTextColor(desired));
            }
        }
    }
}

/// Solves a tooltip bubble paint (authored base, painted fill) so Bevy's
/// linear blend over `backdrop` lands on Flutter's sRGB blend of `paint`
/// at `paint.alpha() * fade`, at every fade step.
///
/// Flutter paints the bubble through a `FadeTransition`: effective alpha
/// `authored * fade`, composited in sRGB over the backdrop. Bevy blends
/// in linear space, and the opacity propagation derives the fill as
/// `base_alpha * fade`, so the returned base carries the solved fill
/// colour with its alpha pre-divided by `fade` (clamped to 1, with the
/// fill colour re-solved per channel when the clamp binds). At fade 0
/// the authored paint is returned unchanged with a transparent fill.
fn matched_tooltip_paint(
    paint: bevy::color::Color,
    backdrop: bevy::color::Color,
    fade: f32,
) -> (bevy::color::Color, bevy::color::Color) {
    let fade = fade.clamp(0.0, 1.0);
    if !fade.is_finite() || fade <= 0.0 {
        return (paint, paint.with_alpha(0.0));
    }
    let nominal_alpha = paint.alpha() * fade;
    let target = srgb_blended_color(paint, backdrop, nominal_alpha).to_linear();
    let backdrop_linear = backdrop.to_linear();
    let base_alpha = (srgb_matched_alpha(paint, backdrop, nominal_alpha) / fade).clamp(0.0, 1.0);
    let fill_alpha = base_alpha * fade;
    let to_srgb = |linear: f32| {
        let linear = linear.clamp(0.0, 1.0);
        if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055f32
                .mul_add(linear.powf(1.0 / 2.4), -0.055)
                .clamp(0.0, 1.0)
        }
    };
    let fill = if fill_alpha > 1e-4 {
        let keep = 1.0 - fill_alpha;
        bevy::color::Color::srgb(
            to_srgb(f32::mul_add(-keep, backdrop_linear.red, target.red) / fill_alpha),
            to_srgb(f32::mul_add(-keep, backdrop_linear.green, target.green) / fill_alpha),
            to_srgb(f32::mul_add(-keep, backdrop_linear.blue, target.blue) / fill_alpha),
        )
        .with_alpha(fill_alpha)
    } else {
        paint.with_alpha(fill_alpha)
    };
    (fill.with_alpha(base_alpha), fill)
}

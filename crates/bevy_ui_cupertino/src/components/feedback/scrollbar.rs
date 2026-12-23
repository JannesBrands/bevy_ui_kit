//! Cupertino scrollbar overlay state.
//!
//! # Delegation to the foundation scrollbar
//!
//! [`CupertinoScrollbarVisibility`] delegates its fade/idle/drag state
//! machine to the foundation
//! `bevy_ui_foundation::scroll::ScrollbarVisibility` (the wrapped
//! [`CupertinoScrollbarVisibility::foundation`] value).
//!
//! It is configured with the iOS timings (`250 ms` fade, `1200 ms`
//! time-to-fade) through its `with_timings` builder and driven through the
//! dragging-aware `advance_with_state` entry point taking a
//! `ScrollbarAdvance` input.
//!
//! The foundation value owns the linear fade controller, the idle hold
//! (reset by scroll, hover, or drag), the pinned-visible modes, and the
//! `fastOutSlowIn` eased opacity. This module mirrors those results into its
//! public fields ([`CupertinoScrollbarVisibility::opacity`],
//! [`CupertinoScrollbarVisibility::fade_progress`],
//! [`CupertinoScrollbarVisibility::idle_secs`]) so hosts and tests keep
//! reading the same surface as before the delegation.
//!
//! One behaviour stays deliberately local, around the foundation opacity:
//! the animated `3 dp → 8 dp` thickness resize over `100 ms`.
//!
//! The foundation switches thickness instantly on hover/track state
//! (Flutter's Material `_thickness` resolver), so the resize is animated here
//! against the drag flag while the painted alpha follows the foundation's
//! eased opacity.
//!
//! Margins, the minimum thumb length, and the dynamic thumb colour likewise
//! stay Cupertino-owned because they are spawn/paint inputs, not state-machine
//! inputs.
//!
//! The wrapped [`ScrollView`] is spawned with `show_scrollbar(false)` so the
//! foundation never spawns its own overlay: the Cupertino track spawned here
//! (carrying this module's visibility state) is the single scrollbar driver
//! routed through [`sync_cupertino_scrollbars_system`].
//!
//! Thumb dragging rides the foundation physics since WP-23-9/CUP-05
//! (= SCROLL-03).
//!
//! The thumb carries the foundation drag bookkeeping (`ScrollbarThumbDrag`,
//! `ScrollPanTracker`, `ScrollbarDragState`) and the observers registered by
//! `bevy_ui_foundation::register_scrollbar_thumb_drag_observers`.
//!
//! A drag moves the owner through
//! [`ScrollViewState::apply_user_offset`](bevy_ui_foundation::ScrollViewState::apply_user_offset)
//! — rubber-banding past the edges under bouncing physics on mobile
//! platforms, clamped into range on desktop platforms.
//!
//! On mobile a release seeds a fling through the drag gates, exactly like
//! Flutter's `position.drag` routing
//! (`widgets/scrollbar.dart:1746-1768,1811,1890-1909`).
//!
//! The track additionally carries a foundation `ScrollbarVisibility`
//! component (no `ScrollViewScrollbarTrack` marker, so the foundation sync
//! pass never paints this bar) whose minima and margins describe the painted
//! thumb the drag ratio is derived from; this module's sync pass paints the
//! thumb's percent geometry from the same inputs.
//!
//! Bevy's native `bevy_ui_widgets::Scrollbar` pair is no longer spawned: its
//! observers wrote the clamped `ScrollPosition` directly, with no rubber-band
//! and no release fling.

use super::{
    Alpha, BVec2, BackgroundColor, BorderRadius, ChildOf, Color, Commands, Component,
    CupertinoDynamicColor, CupertinoThemeData, Entity, IgnoreScroll, IntoUiElement, Node,
    ParentElement, Pickable, PositionType, Query, RelativeCursorPosition, Res, ScrollAxis,
    ScrollView, ScrollbarDragState, ScrollbarVisibilityMode, Time, UiMotionConfig, Val, Without,
    ZIndex,
};
use bevy_ui_foundation::numeric::non_negative_or;

use crate::foundations::haptics::{CupertinoHapticKind, CupertinoHapticRequested};
use bevy::ecs::change_detection::Mut;
use bevy_ui_foundation::EasingCurve;
use bevy_ui_foundation::ScrollBehaviorResource;
use bevy_ui_foundation::ScrollConfig;
use bevy_ui_foundation::ScrollPanTracker;
use bevy_ui_foundation::ScrollPlatform;
use bevy_ui_foundation::scroll::{
    ScrollbarAdvance, ScrollbarThumbDrag, ScrollbarVisibility,
    register_scrollbar_thumb_drag_observers,
};

/// Cupertino scroll preset (found-scroll-sliver WP-4).
///
/// The iOS platform configuration (bouncing physics, normal deceleration) for
/// hosts building scroll views by hand.
///
/// Pass it per view via `ScrollView::scroll_config`, or insert
/// [`cupertino_scroll_behavior`] once as the app-wide resource instead
/// (WP-2/SCROLL-02).
///
/// [`CupertinoScrollbar`] does not apply it implicitly — its own scroll
/// behavior is the later cupertino-components wave.
#[must_use]
pub fn cupertino_scroll_config() -> ScrollConfig {
    ScrollConfig::platform(ScrollPlatform::Ios)
}

/// Cupertino inherited scroll behavior (WP-2/SCROLL-02).
///
/// The resource form of [`cupertino_scroll_config`]: the iOS platform
/// preset (bouncing physics, `platform: Some(Ios)`) plus the
/// Cupertino indicator intent — no overscroll indicator
/// (bouncing physics replaces it, `cupertino/scrollbar.dart`), and no
/// scrollbar switch opinion (the opt-in [`CupertinoScrollbar`] widget
/// owns its bars, so the resource never spawns foundation overlays).
///
/// Insert it once when building the app —
/// `app.insert_resource(cupertino_scroll_behavior())`, before or after
/// adding `UiFoundationPlugin` — and every foundation scroll root
/// without an explicit physics/config inherits the preset live.
///
/// A nearer `ScrollBehaviorComponent` pane ancestor (WP-24-8) still shadows
/// it. Nothing is seeded automatically.
#[must_use]
pub fn cupertino_scroll_behavior() -> ScrollBehaviorResource {
    ScrollBehaviorResource::platform(ScrollPlatform::Ios).with_overscroll(false)
}

// ---------------------------------------------------------------------------
// Scrollbar
// ---------------------------------------------------------------------------

/// Resting thumb thickness in logical pixels
/// (`CupertinoScrollbar.defaultThickness`).
pub const SCROLLBAR_THICKNESS_DP: f32 = 3.0;

/// Thumb thickness while dragged, in logical pixels
/// (`CupertinoScrollbar.defaultThicknessWhileDragging`).
pub const SCROLLBAR_DRAGGED_THICKNESS_DP: f32 = 8.0;

/// Thumb corner radius at rest, in logical pixels
/// (`CupertinoScrollbar.defaultRadius`, `Radius.circular(1.5)`).
pub const SCROLLBAR_DEFAULT_RADIUS_DP: f32 = 1.5;

/// Thumb corner radius while dragged, in logical pixels
/// (`CupertinoScrollbar.defaultRadiusWhileDragging`,
/// `Radius.circular(4.0)`).
pub const SCROLLBAR_DRAGGED_RADIUS_DP: f32 = 4.0;

/// Minimum thumb length kept while overscrolling, in logical pixels
/// (`_kScrollbarMinOverscrollLength`, 8 dp,
/// `cupertino/scrollbar.dart:15,170`).
pub const SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP: f32 = 8.0;

/// Fade duration of the thumb in seconds (`_kScrollbarFadeDuration`).
pub const SCROLLBAR_FADE_DURATION_SECS: f32 = 0.250;

/// Idle hold before the thumb fades out in seconds (`_kScrollbarTimeToFade`).
pub const SCROLLBAR_TIME_TO_FADE_SECS: f32 = 1.200;

/// Duration of the resting/dragged thickness transition in seconds
/// (`_kScrollbarResizeDuration`).
pub const SCROLLBAR_RESIZE_DURATION_SECS: f32 = 0.100;

/// Minimum thumb length in logical pixels (`_kScrollbarMinLength`).
pub const SCROLLBAR_MIN_THUMB_LENGTH_DP: f32 = 36.0;

/// Distance between the bar and the scrollable's main-axis edge in logical
/// pixels (`_kScrollbarMainAxisMargin`).
pub const SCROLLBAR_MAIN_AXIS_MARGIN_DP: f32 = 3.0;

/// Distance between the bar and the scrollable's cross-axis edge in logical
/// pixels (`_kScrollbarCrossAxisMargin`).
pub const SCROLLBAR_CROSS_AXIS_MARGIN_DP: f32 = 3.0;

/// Thumb colour extracted from the iOS 13.1 beta scrollbar
/// (`_kScrollbarColor`).
pub const SCROLLBAR_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0x00, 0x00, 0x00, 0x59),
    Color::srgba_u8(0xFF, 0xFF, 0xFF, 0x80),
);

/// Evaluates Flutter's `Curves.fastOutSlowIn`
/// (`Cubic(0.4, 0.0, 0.2, 1.0)`, `widgets/scrollbar.dart` fade curve) at `t`.
///
/// Re-export of the canonical foundation implementation (identical
/// control points and edge handling to the
/// [`EasingCurve::FastOutSlowIn`] delegation it replaces); the name
/// stays public for host compatibility.
pub use bevy_ui_foundation::scroll::fast_out_slow_in;

/// Evaluates Flutter's `Curves.easeInOut`
/// (`Cubic(0.42, 0.0, 0.58, 1.0)`) at `t`.
///
/// Delegates to the foundation [`EasingCurve::EaseInOut`] variant
/// (identical control points and edge handling); the name stays public
/// for host compatibility.
#[must_use]
pub fn ease_in_out(t: f32) -> f32 {
    EasingCurve::EaseInOut.ease(t)
}

/// Fade, hover, drag, and thickness state of one Cupertino scrollbar overlay.
///
/// The fade/idle/drag state machine is delegated to [`Self::foundation`]
/// with the iOS timings; this type mirrors its results into the public
/// fields below and additionally animates the local thickness resize
/// (see the module docs for the split).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoScrollbarVisibility {
    /// Delegated foundation fade/idle/drag state, configured with the iOS
    /// timings (`250 ms` fade, `1200 ms` time-to-fade).
    ///
    /// Its `opacity` is the linear fade controller mirrored into
    /// [`Self::fade_progress`], and its eased opacity is mirrored into
    /// [`Self::opacity`]. Its thickness fields stay at the resting value
    /// because the visible thickness is the local animated resize.
    pub foundation: ScrollbarVisibility,
    /// Scroll axis of the owning view.
    pub axis: ScrollAxis,
    /// Thumb/track visibility mode (Flutter `thumbVisibility` /
    /// `trackVisibility`).
    pub mode: ScrollbarVisibilityMode,
    /// Eased fade opacity in `0.0..=1.0` (`fastOutSlowIn` of
    /// [`Self::fade_progress`]).
    pub opacity: f32,
    /// Linear fade-controller value in `0.0..=1.0` (Flutter's
    /// `AnimationController` behind the `CurvedAnimation`).
    pub fade_progress: f32,
    /// Whether the pointer rests over the scroll viewport.
    pub hovered: bool,
    /// Whether the thumb is currently being dragged.
    pub dragging: bool,
    /// Seconds since the last scroll, hover, or drag movement.
    pub idle_secs: f32,
    /// Current cross-axis thickness in logical pixels.
    pub thickness: f32,
    /// Resting thumb thickness (Flutter's `thickness`, default 3 dp).
    pub resting_thickness: f32,
    /// Dragged thumb thickness (Flutter's
    /// `thicknessWhileDragging`, default 8 dp).
    pub dragged_thickness: f32,
    /// Current thumb corner radius in logical pixels, animated with
    /// the thickness over the same 100 ms resize.
    pub radius: f32,
    /// Resting thumb corner radius (Flutter's `radius`, default
    /// 1.5 dp).
    pub resting_radius: f32,
    /// Dragged thumb corner radius (Flutter's
    /// `radiusWhileDragging`, default 4 dp).
    pub dragged_radius: f32,
    /// Minimum overscroll thumb length (Flutter's
    /// `_kScrollbarMinOverscrollLength`, 8 dp).
    pub min_overscroll_dp: f32,
    /// Last observed scroll offset, used to detect movement.
    pub last_offset: bevy::math::Vec2,
}

impl Default for CupertinoScrollbarVisibility {
    fn default() -> Self {
        Self::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto)
    }
}

impl CupertinoScrollbarVisibility {
    /// Creates hidden-at-rest state for `axis`.
    ///
    /// The idle timer starts past the fade threshold so a freshly spawned bar
    /// stays hidden until the first scroll, hover, or drag, matching Flutter's
    /// `RawScrollbar`.
    #[must_use]
    pub const fn new(axis: ScrollAxis, mode: ScrollbarVisibilityMode) -> Self {
        // WP-9/S-19 adoption: the delegated value now starts from the
        // Flutter `RawScrollbar` primitive defaults (`new_raw`: 6 dp /
        // 18 dp / square) instead of the Material `new` values
        // (8 dp / 48 dp / stadium); the Cupertino geometry that paints
        // (3 dp resting thickness below, 36 dp native min thumb, the
        // local 1.5 dp radius) stays owned by this module.
        // `with_timings` also moves the hidden-at-rest idle sentinel from
        // the foundation's 600 ms default to the iOS 1200 ms hold, and the
        // thickness pair pins the foundation value at the resting 3 dp:
        // the visible thickness is the local animated resize, not the
        // foundation's instant hover/track switch.
        let foundation = ScrollbarVisibility::new_raw(axis, mode)
            .with_timings(SCROLLBAR_FADE_DURATION_SECS, SCROLLBAR_TIME_TO_FADE_SECS)
            .with_thickness(SCROLLBAR_THICKNESS_DP, SCROLLBAR_THICKNESS_DP);
        Self {
            foundation,
            axis,
            mode,
            opacity: if mode.thumb_visibility() { 1.0 } else { 0.0 },
            fade_progress: if mode.thumb_visibility() { 1.0 } else { 0.0 },
            hovered: false,
            dragging: false,
            idle_secs: SCROLLBAR_TIME_TO_FADE_SECS,
            thickness: SCROLLBAR_THICKNESS_DP,
            resting_thickness: SCROLLBAR_THICKNESS_DP,
            dragged_thickness: SCROLLBAR_DRAGGED_THICKNESS_DP,
            radius: SCROLLBAR_DEFAULT_RADIUS_DP,
            resting_radius: SCROLLBAR_DEFAULT_RADIUS_DP,
            dragged_radius: SCROLLBAR_DRAGGED_RADIUS_DP,
            min_overscroll_dp: SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP,
            last_offset: bevy::math::Vec2::ZERO,
        }
    }

    /// Resting thumb thickness in logical pixels.
    #[must_use]
    pub const fn thumb_thickness() -> f32 {
        SCROLLBAR_THICKNESS_DP
    }

    /// Dragged thumb thickness in logical pixels.
    #[must_use]
    pub const fn dragged_thickness() -> f32 {
        SCROLLBAR_DRAGGED_THICKNESS_DP
    }

    /// Whether the thumb should currently be fully opaque.
    ///
    /// Reads the mirrored public fields (kept in step with
    /// [`Self::foundation`] by every [`Self::advance`]), so direct field
    /// writes by hosts are honoured exactly as before the delegation.
    #[must_use]
    pub fn target_opacity(&self, scrollable: bool) -> f32 {
        if !scrollable {
            0.0
        } else if self.mode.thumb_visibility()
            || self.hovered
            || self.dragging
            || self.idle_secs < SCROLLBAR_TIME_TO_FADE_SECS
        {
            1.0
        } else {
            0.0
        }
    }

    /// Advances the fade and thickness transitions by `dt_secs`.
    ///
    /// `scrolled` resets the idle timer, `hovered` reveals the thumb, and
    /// `dragging` grows it from 3 dp to 8 dp. `scrollable` is `false` when the
    /// content fits the viewport, in which case the bar hides entirely.
    /// Reduced Motion snaps every transition to its target.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "public advance API mirroring Flutter's scrollbar state inputs; each flag is read independently"
    )]
    pub fn advance(
        &mut self,
        dt_secs: f32,
        scrolled: bool,
        hovered: bool,
        dragging: bool,
        scrollable: bool,
        reduced_motion: bool,
    ) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(1.0)
        } else {
            0.0
        };
        self.hovered = hovered;
        self.dragging = dragging;
        // Keep the foundation's movement detector in step with the public
        // field hosts/tests mutate between advances.
        self.foundation.last_offset = self.last_offset;

        // Delegate the fade/idle/drag state machine: the foundation value
        // (configured with the iOS 250 ms / 1200 ms timings) owns the
        // linear fade controller, the idle hold reset by scroll/hover/
        // drag, the pinned-visible modes, and the reduced-motion snap.
        // `advance_with_state` also writes its `dragged` flag from the
        // input, which pins the target opacity while dragging.
        self.foundation.advance_with_state(
            dt_secs,
            ScrollbarAdvance {
                scrolled,
                hovered,
                dragging,
                scrollable,
                reduced_motion,
            },
        );
        // Mirror the delegated results into the public fields. The
        // foundation `opacity` is the linear controller value; the
        // painted opacity is that value through `fastOutSlowIn`
        // (`eased_opacity`), which is what `opacity` has always meant here.
        // Under reduced motion the foundation snaps to the target, so the
        // eased mirror is exactly the target (`0.0`/`1.0`) as before.
        self.fade_progress = self.foundation.opacity;
        self.opacity = self.foundation.eased_opacity();
        self.idle_secs = self.foundation.idle_secs;

        // WP-10 haptics anchor (pickers-owned wave): Flutter fires a
        // medium-impact haptic when the drag resize completes
        // (`cupertino/scrollbar.dart:198`) — this transition is its
        // emit site once WP-10 lands; no event is defined here yet.
        let target_thickness = if dragging {
            self.dragged_thickness
        } else {
            self.resting_thickness
        };
        let target_radius = if dragging {
            self.dragged_radius
        } else {
            self.resting_radius
        };

        if reduced_motion {
            self.thickness = target_thickness;
            self.radius = target_radius;
            return;
        }

        // The transitions that stay local: the full resting -> dragged
        // ranges take the whole 100 ms resize duration (the foundation
        // switches thickness instantly, so it cannot express this
        // animation). Radius lerps over the same controller value.
        let resize_range = self.dragged_thickness - self.resting_thickness;
        let resize_step = (dt / SCROLLBAR_RESIZE_DURATION_SECS * resize_range).abs();
        self.thickness = approach(self.thickness, target_thickness, resize_step);
        let radius_range = self.dragged_radius - self.resting_radius;
        let radius_step = (dt / SCROLLBAR_RESIZE_DURATION_SECS * radius_range).abs();
        self.radius = approach(self.radius, target_radius, radius_step);
    }
}

/// Moves `value` towards `target` by at most `step`.
fn approach(value: f32, target: f32, step: f32) -> f32 {
    if step <= 0.0 || !step.is_finite() {
        return value;
    }
    if value < target {
        (value + step).min(target)
    } else if value > target {
        (value - step).max(target)
    } else {
        target
    }
}

/// Track entity of a [`CupertinoScrollbar`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoScrollbarTrack {
    /// Owning scroll view entity.
    pub owner: Entity,
}

/// Thumb entity of a [`CupertinoScrollbar`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoScrollbarThumb {
    /// Track entity this thumb belongs to.
    pub track: Entity,
}

/// Builder wrapping a [`ScrollView`] with the iOS scrollbar overlay.
///
/// The scroll view is spawned without the primitive's Material scrollbar;
/// this builder adds its own track, thumb, and [`CupertinoScrollbarVisibility`]
/// state so the iOS thickness and fade timings apply.
///
/// Thumb dragging is handled by the foundation thumb-drag observers
/// (`register_scrollbar_thumb_drag_observers`, WP-23-9/CUP-05): a drag
/// drives the owner through
/// [`ScrollViewState::apply_user_offset`](bevy_ui_foundation::ScrollViewState::apply_user_offset)
/// at Flutter's `getTrackToScroll` ratio over the painted thumb.
///
/// Under bouncing physics the thumb rubber-bands past the edges and a mobile
/// release seeds a fling, exactly like Flutter's `position.drag` routing
/// (`widgets/scrollbar.dart:1746-1768,1811,1890-1909`). Desktop platforms
/// (per the owner's `ScrollConfig`) clamp the drag target into range and
/// release at velocity zero.
///
/// Track presses never page (WP-14/C54): the track is `Pickable::IGNORE`, so
/// only thumb drags (and content presses) reach the picking backend, matching
/// iOS.
///
/// [`Self::spawn`] takes `&mut self` because queued child elements cannot be
/// cloned; they are moved into the spawned scroll view.
pub struct CupertinoScrollbar {
    axis: ScrollAxis,
    children: Vec<crate::foundation::AnyUiElement>,
    mode: ScrollbarVisibilityMode,
    extents: Option<(bevy::math::Vec2, bevy::math::Vec2)>,
    thickness_dp: f32,
    dragged_thickness_dp: f32,
    radius_dp: f32,
    dragged_radius_dp: f32,
    min_overscroll_dp: f32,
    scroll_root: Option<Entity>,
}

impl Default for CupertinoScrollbar {
    fn default() -> Self {
        Self::new(ScrollAxis::Vertical)
    }
}

impl CupertinoScrollbar {
    /// Creates a vertical scrollbar around an empty scroll view.
    #[must_use]
    pub const fn new(axis: ScrollAxis) -> Self {
        Self {
            axis,
            children: Vec::new(),
            mode: ScrollbarVisibilityMode::Auto,
            extents: None,
            thickness_dp: SCROLLBAR_THICKNESS_DP,
            dragged_thickness_dp: SCROLLBAR_DRAGGED_THICKNESS_DP,
            radius_dp: SCROLLBAR_DEFAULT_RADIUS_DP,
            dragged_radius_dp: SCROLLBAR_DRAGGED_RADIUS_DP,
            min_overscroll_dp: SCROLLBAR_MIN_OVERSCROLL_LENGTH_DP,
            scroll_root: None,
        }
    }

    /// Creates a vertical scrollbar.
    #[must_use]
    pub const fn vertical() -> Self {
        Self::new(ScrollAxis::Vertical)
    }

    /// Creates a horizontal scrollbar.
    #[must_use]
    pub const fn horizontal() -> Self {
        Self::new(ScrollAxis::Horizontal)
    }

    /// Queues a child element for the wrapped scroll view.
    #[must_use]
    pub fn child(mut self, child: impl IntoUiElement) -> Self {
        self.children.push(child.into_any());
        self
    }

    /// Pins the thumb visible instead of fading it out at rest.
    #[must_use]
    pub const fn thumb_visibility(mut self, visible: bool) -> Self {
        self.mode = self.mode.with_thumb_visibility(visible);
        self
    }

    /// Paints the track behind the thumb.
    #[must_use]
    pub const fn track_visibility(mut self, visible: bool) -> Self {
        self.mode = self.mode.with_track_visibility(visible);
        self
    }

    /// Overrides the resting thumb thickness (Flutter's `thickness`,
    /// default 3 dp). Non-finite/negative values clamp to 0.
    #[must_use]
    pub const fn thickness(mut self, thickness_dp: f32) -> Self {
        self.thickness_dp = non_negative_or(thickness_dp, 0.0);
        self
    }

    /// Overrides the dragged thumb thickness (Flutter's
    /// `thicknessWhileDragging`, default 8 dp).
    #[must_use]
    pub const fn thickness_while_dragging(mut self, thickness_dp: f32) -> Self {
        self.dragged_thickness_dp = non_negative_or(thickness_dp, 0.0);
        self
    }

    /// Overrides the resting thumb corner radius (Flutter's
    /// `radius`, default 1.5 dp).
    #[must_use]
    pub const fn radius(mut self, radius_dp: f32) -> Self {
        self.radius_dp = non_negative_or(radius_dp, 0.0);
        self
    }

    /// Overrides the dragged thumb corner radius (Flutter's
    /// `radiusWhileDragging`, default 4 dp).
    #[must_use]
    pub const fn radius_while_dragging(mut self, radius_dp: f32) -> Self {
        self.dragged_radius_dp = non_negative_or(radius_dp, 0.0);
        self
    }

    /// Overrides the minimum overscroll thumb length (Flutter's
    /// `_kScrollbarMinOverscrollLength`, default 8 dp).
    ///
    /// Wired into the painted thumb geometry and the drag ratio by the sync
    /// pass (WP-14/C54 + WP-23-9).
    #[must_use]
    pub const fn min_overscroll(mut self, min_overscroll_dp: f32) -> Self {
        self.min_overscroll_dp = non_negative_or(min_overscroll_dp, 0.0);
        self
    }

    /// Attaches the scrollbar to an existing scroll view root (WP-14/C54)
    /// instead of spawning a wrapped one.
    ///
    /// This is the `scroll_entity` binding pattern: the target must already
    /// carry the foundation `ScrollViewState`/`ScrollPosition` pair (e.g. a
    /// host-built `ScrollView`), and the track/thumb are spawned as its
    /// children. Queued [`Self::child`] elements belong to the owned-view mode
    /// and are not spawned here.
    #[must_use]
    pub const fn scroll_entity(mut self, entity: Entity) -> Self {
        self.scroll_root = Some(entity);
        self
    }

    /// Returns the attached scroll root, if any.
    #[must_use]
    pub const fn linked_scroll_entity(&self) -> Option<Entity> {
        self.scroll_root
    }

    /// Pins viewport and content extents (useful headless and for content
    /// sized outside the UI layout pass).
    #[must_use]
    pub const fn extents(mut self, viewport: bevy::math::Vec2, content: bevy::math::Vec2) -> Self {
        self.extents = Some((viewport, content));
        self
    }

    /// Spawns the wrapped scroll view and its scrollbar under `parent`
    /// (or attaches to the [`Self::scroll_entity`] target instead).
    ///
    /// Returns the scroll view root entity.
    pub fn spawn(&mut self, commands: &mut Commands, parent: Entity) -> Entity {
        let root = if let Some(target) = self.scroll_root {
            debug_assert!(
                self.children.is_empty(),
                "children belong to the owned-scroll-view mode; \
                 an attached scrollbar spawns only its track/thumb"
            );
            target
        } else {
            let mut view = ScrollView::new(self.axis).show_scrollbar(false);
            if let Some((viewport, content)) = self.extents {
                view = view.extents(viewport, content);
            }
            for child in std::mem::take(&mut self.children) {
                view = view.child(child);
            }
            view.spawn_into(commands, Some(parent))
        };

        let horizontal = self.axis == ScrollAxis::Horizontal;
        let mut visibility = CupertinoScrollbarVisibility::new(self.axis, self.mode);
        visibility.resting_thickness = self.thickness_dp;
        visibility.dragged_thickness = self.dragged_thickness_dp;
        visibility.thickness = self.thickness_dp;
        visibility.resting_radius = self.radius_dp;
        visibility.dragged_radius = self.dragged_radius_dp;
        visibility.radius = self.radius_dp;
        visibility.min_overscroll_dp = self.min_overscroll_dp;

        let mut track_node = Node {
            position_type: PositionType::Absolute,
            ..Node::default()
        };
        if horizontal {
            track_node.left = Val::Px(SCROLLBAR_MAIN_AXIS_MARGIN_DP);
            track_node.right = Val::Px(SCROLLBAR_MAIN_AXIS_MARGIN_DP);
            track_node.bottom = Val::Px(SCROLLBAR_CROSS_AXIS_MARGIN_DP);
            track_node.width = Val::Percent(100.0);
            track_node.height = Val::Px(self.thickness_dp);
        } else {
            track_node.top = Val::Px(SCROLLBAR_MAIN_AXIS_MARGIN_DP);
            track_node.bottom = Val::Px(SCROLLBAR_MAIN_AXIS_MARGIN_DP);
            track_node.right = Val::Px(SCROLLBAR_CROSS_AXIS_MARGIN_DP);
            track_node.height = Val::Percent(100.0);
            track_node.width = Val::Px(self.thickness_dp);
        }

        // WP-23-9/CUP-05: the drag/geometry config the foundation
        // thumb-drag observers and this module's thumb paint read.
        // No `ScrollViewScrollbarTrack` marker: without it the
        // foundation sync pass never advances or paints this bar —
        // Cupertino's own visibility/sync owns the paint, the
        // foundation only supplies the drag physics.
        let drag_visibility = ScrollbarVisibility::new_raw(self.axis, self.mode)
            .with_timings(SCROLLBAR_FADE_DURATION_SECS, SCROLLBAR_TIME_TO_FADE_SECS)
            .with_thickness(self.thickness_dp, self.thickness_dp)
            .with_min_thumb_length(SCROLLBAR_MIN_THUMB_LENGTH_DP)
            .with_min_overscroll_length(Some(self.min_overscroll_dp))
            .with_main_axis_margin(SCROLLBAR_MAIN_AXIS_MARGIN_DP)
            .with_cross_axis_margin(SCROLLBAR_CROSS_AXIS_MARGIN_DP)
            .with_corner_radius(self.radius_dp);

        let track = commands
            .spawn((
                track_node,
                // WP-14/C54: track presses never page (iOS tracks
                // do not page), so the track itself is not pickable;
                // the pickable thumb child keeps thumb dragging.
                Pickable::IGNORE,
                BackgroundColor(Color::NONE),
                ZIndex(1_000),
                IgnoreScroll(BVec2::TRUE),
                drag_visibility,
                CupertinoScrollbarTrack { owner: root },
                visibility,
                ChildOf(root),
            ))
            .id();

        // The thumb is a plain node (like the foundation bar's): the
        // sync pass paints its main-axis percent size/position and
        // cross-axis fill from the owner state, and the foundation
        // thumb-drag observers drive the owner through
        // `apply_user_offset` (rubber-band + release fling).
        let mut thumb_node = Node {
            position_type: PositionType::Absolute,
            border_radius: BorderRadius::all(Val::Px(self.radius_dp)),
            ..Node::default()
        };
        if horizontal {
            thumb_node.top = Val::Px(0.0);
            thumb_node.left = Val::Percent(0.0);
            thumb_node.width = Val::Percent(100.0);
            thumb_node.height = Val::Percent(100.0);
        } else {
            thumb_node.left = Val::Px(0.0);
            thumb_node.top = Val::Percent(0.0);
            thumb_node.height = Val::Percent(100.0);
            thumb_node.width = Val::Percent(100.0);
        }
        let thumb = commands
            .spawn((
                thumb_node,
                BackgroundColor(Color::NONE),
                ScrollbarDragState::default(),
                ScrollPanTracker::default(),
                ScrollbarThumbDrag::default(),
                CupertinoScrollbarThumb { track },
                ChildOf(track),
            ))
            .id();

        register_scrollbar_thumb_drag_observers(commands, thumb, track, root, self.axis);

        root
    }
}

/// Advances every Cupertino scrollbar's fade/thickness state and repaints its
/// track and thumb.
pub fn sync_cupertino_scrollbars_system(
    time: Option<Res<Time>>,
    theme: Res<CupertinoThemeData>,
    motion: Option<Res<UiMotionConfig>>,
    views: Query<(
        &crate::foundation::ScrollViewState,
        Option<&RelativeCursorPosition>,
    )>,
    mut tracks: Query<
        (
            Entity,
            &CupertinoScrollbarTrack,
            &mut CupertinoScrollbarVisibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&mut ScrollbarVisibility>,
        ),
        Without<CupertinoScrollbarThumb>,
    >,
    mut thumbs: Query<
        (
            &CupertinoScrollbarThumb,
            &ScrollbarDragState,
            &mut BackgroundColor,
            &mut Node,
        ),
        Without<CupertinoScrollbarTrack>,
    >,
    mut commands: Commands,
) {
    let dt = time.map_or_default(|time| time.delta_secs());
    let reduced_motion = crate::components::shared::reduced_motion(Some(&theme), motion.as_deref());

    let dragged_tracks: Vec<Entity> = thumbs
        .iter()
        .filter(|(_, drag, _, _)| drag.dragging)
        .map(|(thumb, _, _, _)| thumb.track)
        .collect();

    for (track_entity, track, mut visibility, mut node, mut background, drag_visibility) in
        &mut tracks
    {
        let Ok((state, cursor)) = views.get(track.owner) else {
            continue;
        };
        let main_range = match visibility.axis {
            ScrollAxis::Horizontal => state.max_offset().x,
            _ => state.max_offset().y,
        };
        let scrollable = main_range > 0.5;
        let scrolled = (state.offset - visibility.last_offset).abs().max_element() > 0.05;
        visibility.last_offset = state.offset;
        let hovered = cursor.is_some_and(|cursor| cursor.cursor_over);
        // Thumbs record the track they belong to, so the drag lookup must use
        // the track entity, not the scroll view it wraps.
        let dragging = dragged_tracks.contains(&track_entity);

        // Flutter `scrollbar.dart:198`: grabbing the thumb ticks Medium
        // (the `handleThumbPress` edge only, not every dragged frame).
        if dragging && !visibility.dragging {
            commands.trigger(CupertinoHapticRequested::new(
                track_entity,
                CupertinoHapticKind::Medium,
            ));
        }
        visibility.advance(dt, scrolled, hovered, dragging, scrollable, reduced_motion);

        // WP-23-9/CUP-05: keep the foundation drag-geometry component
        // in step with the Cupertino-owned inputs (axis, mode and the
        // overscroll minimum), so the drag ratio derives from the
        // same painted thumb this pass paints below. The component
        // carries no `ScrollViewScrollbarTrack` marker, so nothing in
        // the foundation sync pass advances or repaints it.
        if let Some(mut drag_visibility) = drag_visibility {
            drag_visibility.axis = visibility.axis;
            drag_visibility.mode = visibility.mode;
            let synced =
                drag_visibility.with_min_overscroll_length(Some(visibility.min_overscroll_dp));
            if synced.min_overscroll_length_px != drag_visibility.min_overscroll_length_px {
                drag_visibility.min_overscroll_length_px = synced.min_overscroll_length_px;
            }
        }

        let thickness = Val::Px(visibility.thickness);
        let radius = BorderRadius::all(Val::Px(visibility.radius));
        match visibility.axis {
            ScrollAxis::Horizontal => {
                if node.height != thickness {
                    node.height = thickness;
                }
            }
            _ => {
                if node.width != thickness {
                    node.width = thickness;
                }
            }
        }
        if node.border_radius != radius {
            node.border_radius = radius;
        }

        // Pin the track's main-axis length to the traversable extent
        // (viewport minus both main-axis margins), the same pin the
        // foundation sync applies to its own bars: the thumb's
        // percent size/position below is relative to the track node,
        // so the node must span exactly the traversable length once
        // the viewport is measured (WP-23-9/CUP-05).
        pin_track_length(&mut node, visibility.axis, state.viewport_extent);

        let track_color = if visibility.mode.track_visibility() {
            // Flutter paints with `color.withOpacity(color.opacity * fade)`
            // (`scrollbar.dart`): the painted alpha is the base colour's own
            // alpha (0x59 light / 0x80 dark) scaled by the fade, never the
            // fade alone.
            let base = theme.resolved_color(&SCROLLBAR_COLOR);
            base.with_alpha(base.alpha() * visibility.opacity.clamp(0.0, 1.0))
        } else {
            Color::NONE
        };
        if background.0 != track_color {
            background.0 = track_color;
        }
    }

    for (thumb, _, mut background, mut node) in &mut thumbs {
        let Ok((_, track, visibility, _, _, _)) = tracks.get(thumb.track) else {
            continue;
        };
        // Same composition as the track: `base_alpha * opacity` (Flutter's
        // `color.withOpacity(color.opacity * fade)`), so a fully faded-in
        // thumb keeps the token's 0x59 alpha instead of painting opaque.
        let base = theme.resolved_color(&SCROLLBAR_COLOR);
        let color = base.with_alpha(base.alpha() * visibility.opacity.clamp(0.0, 1.0));
        if background.0 != color {
            background.0 = color;
        }
        let radius = BorderRadius::all(Val::Px(visibility.radius));
        if node.border_radius != radius {
            node.border_radius = radius;
        }

        // WP-23-9/CUP-05: paint the thumb's main-axis percent
        // geometry from the same source the foundation drag ratio
        // reads (see `paint_thumb_geometry`).
        let Ok((state, _)) = views.get(track.owner) else {
            continue;
        };
        paint_thumb_geometry(&mut node, visibility, state);
    }
}

/// Main-axis component of `value` for a single-axis bar.
const fn axis_main(axis: ScrollAxis, value: bevy::math::Vec2) -> f32 {
    match axis {
        ScrollAxis::Horizontal => value.x,
        _ => value.y,
    }
}

/// Traversable track length for a viewport main extent: the extent
/// minus both main-axis margins.
fn traversable_track_length(axis: ScrollAxis, viewport_extent: bevy::math::Vec2) -> f32 {
    let viewport_main = axis_main(axis, viewport_extent);
    2.0f32.mul_add(-SCROLLBAR_MAIN_AXIS_MARGIN_DP, viewport_main)
}

/// Pins the track node's main-axis length to the traversable extent.
///
/// Clears the trailing inset (the foundation sync's pin for its own bars),
/// once the viewport is measured.
fn pin_track_length(node: &mut Mut<'_, Node>, axis: ScrollAxis, viewport_extent: bevy::math::Vec2) {
    let traversable = traversable_track_length(axis, viewport_extent);
    if !traversable.is_finite() || traversable <= 0.0 {
        return;
    }
    if axis == ScrollAxis::Horizontal {
        let width = Val::Px(traversable);
        if node.width != width {
            node.width = width;
        }
        if node.right != Val::Auto {
            node.right = Val::Auto;
        }
    } else {
        let height = Val::Px(traversable);
        if node.height != height {
            node.height = height;
        }
        if node.bottom != Val::Auto {
            node.bottom = Val::Auto;
        }
    }
}

/// Paints the thumb node's main-axis percent size and position.
///
/// Reads `thumb_fraction_and_offset_for_with_min` with the 36 dp minimum,
/// the configured overscroll minimum (Flutter's `_setThumbExtent` mapping,
/// `widgets/scrollbar.dart:422-460`, WP-14/C54) and the traversable track
/// length, i.e. the same source the foundation drag ratio reads. The track
/// node is pinned to that traversable length above, so the fractions read
/// directly as percents of the track. Paint-mirrored (reversed) views mirror
/// the start, as in the foundation sync pass.
fn paint_thumb_geometry(
    node: &mut Mut<'_, Node>,
    visibility: &CupertinoScrollbarVisibility,
    state: &crate::foundation::ScrollViewState,
) {
    let traversable = traversable_track_length(visibility.axis, state.viewport_extent);
    if !traversable.is_finite() || traversable <= 0.0 {
        return;
    }
    let (fraction, normalized) = state.thumb_fraction_and_offset_for_with_min(
        visibility.axis,
        SCROLLBAR_MIN_THUMB_LENGTH_DP,
        Some(visibility.min_overscroll_dp),
        traversable,
    );
    let normalized = if state.paint_mirrored() && visibility.axis == state.axis {
        1.0 - normalized
    } else {
        normalized
    };
    let size_pct = (fraction * 100.0).clamp(0.0, 100.0);
    let start_pct = (normalized * (1.0 - fraction) * 100.0).clamp(0.0, 100.0 - size_pct);
    if visibility.axis == ScrollAxis::Horizontal {
        let width = Val::Percent(size_pct);
        let left = Val::Percent(start_pct);
        if node.width != width {
            node.width = width;
        }
        if node.left != left {
            node.left = left;
        }
    } else {
        let height = Val::Percent(size_pct);
        let top = Val::Percent(start_pct);
        if node.height != height {
            node.height = height;
        }
        if node.top != top {
            node.top = top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_easings_delegate_to_foundation_curves() {
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert_eq!(
                fast_out_slow_in(t),
                EasingCurve::FastOutSlowIn.ease(t),
                "t={t}"
            );
            assert_eq!(ease_in_out(t), EasingCurve::EaseInOut.ease(t), "t={t}");
        }
        assert_eq!(fast_out_slow_in(f32::NAN), 0.0);
        assert_eq!(ease_in_out(-1.0), 0.0);
        assert_eq!(ease_in_out(2.0), 1.0);
    }

    #[test]
    fn scroll_behavior_preset_matches_cupertino_scroll_config() {
        // WP-2/SCROLL-02: the resource form carries exactly the iOS
        // preset config (bouncing via `ScrollConfig::platform(Ios)`,
        // `widgets/scroll_configuration.dart:227-257`), with the
        // Cupertino switch intent: no overscroll indicator (bouncing
        // replaces it) and no scrollbar opinion (the opt-in
        // `CupertinoScrollbar` widget owns its bars).
        let behavior = cupertino_scroll_behavior();
        assert_eq!(behavior.config, cupertino_scroll_config());
        assert_eq!(behavior.config.platform, Some(ScrollPlatform::Ios));
        assert_eq!(behavior.overscroll, Some(false));
        assert_eq!(behavior.scrollbars, None);
    }
}

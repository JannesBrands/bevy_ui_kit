//! Scrollbar overlay state and spawning.

use super::constants::RAW_SCROLLBAR_MIN_THUMB_DP;
use super::constants::RAW_SCROLLBAR_THICKNESS_DP;
use super::constants::SCROLLBAR_FADE_DURATION_SECS;
use super::constants::SCROLLBAR_HOVER_DURATION_SECS;
use super::constants::SCROLLBAR_HOVER_THICKNESS_PX;
use super::constants::SCROLLBAR_MIN_THUMB_LENGTH_PX;
use super::constants::SCROLLBAR_THICKNESS_PX;
use super::constants::SCROLLBAR_THUMB_COLOR;
use super::constants::SCROLLBAR_TIME_TO_FADE_SECS;
use super::constants::SCROLLBAR_TRACK_COLOR;
use super::easing::fast_out_slow_in;
use super::physics::ScrollAxis;
use crate::numeric::{lerp_srgba, move_towards};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::math::Vec2;

/// Marker for the scrollbar track spawned by [`super::view::ScrollView::show_scrollbar`].
///
/// This is the foundation's own overlay marker, distinct from Bevy's
/// native `bevy_ui_widgets::Scrollbar` widget track (whose drag writes
/// `ScrollPosition` clamped): foundation bars drive the owner through
/// [`super::state::ScrollViewState::apply_user_offset`] instead.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollViewScrollbarTrack;

/// Marker for the scrollbar thumb spawned by [`super::view::ScrollView::show_scrollbar`].
///
/// Distinct from Bevy's native `bevy::ui_widgets::ScrollbarThumb`: the
/// foundation thumb is a plain painted node driven by this crate's own
/// drag observers (rubber-band/fling via `apply_user_offset`), while the
/// native thumb's observers write `ScrollPosition` directly (clamped).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ScrollViewScrollbarThumb;

/// Deprecated alias for [`ScrollViewScrollbarTrack`].
#[deprecated(
    note = "renamed to `ScrollViewScrollbarTrack` so the foundation marker cannot collide with Bevy's native scrollbar types when both preludes are glob-imported"
)]
#[allow(
    deprecated,
    reason = "the alias definition itself is the deprecation surface"
)]
pub type ScrollbarTrack = ScrollViewScrollbarTrack;

/// Deprecated alias for [`ScrollViewScrollbarThumb`].
#[deprecated(
    note = "renamed to `ScrollViewScrollbarThumb` so the foundation marker cannot collide with Bevy's native `bevy_ui_widgets::ScrollbarThumb` when both preludes are glob-imported"
)]
#[allow(
    deprecated,
    reason = "the alias definition itself is the deprecation surface"
)]
pub type ScrollbarThumb = ScrollViewScrollbarThumb;

/// Visibility mode of a scrollbar overlay (Flutter's `thumbVisibility` /
/// `trackVisibility` pair).
///
/// The enum replaces the two booleans because `track && !thumb` is not a
/// paintable state: a visible track always pins the thumb visible.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScrollbarVisibilityMode {
    /// Thumb fades in on scroll/hover and out at rest; no track is painted.
    #[default]
    Auto,
    /// Thumb is pinned visible; no track is painted.
    ThumbOnly,
    /// Thumb is pinned visible and a track is painted behind it.
    ThumbAndTrack,
}

impl ScrollbarVisibilityMode {
    /// Returns `true` when the thumb is pinned visible (Flutter
    /// `thumbVisibility`).
    #[must_use]
    pub const fn thumb_visibility(self) -> bool {
        !matches!(self, Self::Auto)
    }

    /// Returns `true` when a track paints behind the thumb (Flutter
    /// `trackVisibility`).
    #[must_use]
    pub const fn track_visibility(self) -> bool {
        matches!(self, Self::ThumbAndTrack)
    }

    /// Returns the mode with the thumb pinned (or released to fade).
    #[must_use]
    pub const fn with_thumb_visibility(self, visible: bool) -> Self {
        if visible {
            match self {
                Self::ThumbAndTrack => self,
                _ => Self::ThumbOnly,
            }
        } else {
            Self::Auto
        }
    }

    /// Returns the mode with the track painted (or removed, keeping a pinned
    /// thumb pinned).
    #[must_use]
    pub const fn with_track_visibility(self, visible: bool) -> Self {
        match (self, visible) {
            (_, true) => Self::ThumbAndTrack,
            (Self::ThumbAndTrack, false) => Self::ThumbOnly,
            (mode, false) => mode,
        }
    }
}

/// Which edge of the viewport a scrollbar track pins to (Flutter's
/// `Scrollbar` orientation/`TextDirection` geometry,
/// `widgets/scrollbar.dart:484-494`; found-scroll-sliver WP-9/S-20).
///
/// [`Self::End`] is the historical default: the trailing edge (right for
/// a vertical bar, bottom for a horizontal one — left in RTL, which this
/// crate does not derive automatically). [`Self::Start`] pins to the
/// leading edge (left/top).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScrollbarSide {
    /// Leading edge (left for vertical bars, top for horizontal ones).
    Start,
    /// Trailing edge (right for vertical bars, bottom for horizontal
    /// ones) — the default.
    #[default]
    End,
}

/// Inputs to [`ScrollbarVisibility::advance_with_state`].
///
/// The struct form keeps the dragging-aware entry point extensible without
/// growing the legacy [`ScrollbarVisibility::advance`] signature, whose
/// behaviour (including leaving [`ScrollbarVisibility::dragged`] to the
/// caller) is unchanged for existing callers such as the built-in sync
/// system and the Material layer.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each input mirrors one Flutter scrollbar state flag and is read independently"
)]
pub struct ScrollbarAdvance {
    /// Whether the view scrolled since the last frame.
    pub scrolled: bool,
    /// Whether the pointer is over the painted scrollbar strip.
    pub hovered: bool,
    /// Whether the thumb is currently being dragged.
    pub dragging: bool,
    /// Whether the content overflows the viewport.
    pub scrollable: bool,
    /// Whether reduced motion snaps every transition.
    pub reduced_motion: bool,
}

impl ScrollbarAdvance {
    /// Creates an advance input set.
    #[must_use]
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "constructor mirrors the struct fields one-for-one; each flag is read independently"
    )]
    pub const fn new(
        scrolled: bool,
        hovered: bool,
        dragging: bool,
        scrollable: bool,
        reduced_motion: bool,
    ) -> Self {
        Self {
            scrolled,
            hovered,
            dragging,
            scrollable,
            reduced_motion,
        }
    }
}

/// Returns `value` when it is a usable padding (finite, non-negative),
/// otherwise `0`.
const fn sanitized_padding(value: f32) -> f32 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

/// Returns `value` when it is a usable timing (finite, positive), otherwise
/// the `fallback` default.
const fn sanitized_timing(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Fade, hover, and thickness state for one spawned scrollbar overlay.
///
/// This mirrors Flutter's `RawScrollbar`/`Scrollbar` state machine:
///
/// * the thumb is **hidden at rest** (`thumbVisibility` defaults to `false`),
/// * scrolling or hovering the painted scrollbar strip fades it in over
///   [`Self::fade_duration_secs`] (default `300 ms`) through
///   `Curves.fastOutSlowIn` (a linear controller value painted through the
///   cubic, flipped on the way out) — hovering the scroll *content* away
///   from the strip does not reveal it
///   (`_MaterialScrollbarState.handleHover` only forwards the fade when
///   `isPointerOverScrollbar(..., forHover: true)` holds,
///   `material_ui/scrollbar.dart:407-424`),
/// * after [`Self::time_to_fade_secs`] (default `600 ms`) without movement
///   it fades out again over the fade duration,
/// * hovering the strip **with a visible track** switches the thickness
///   instantly from `8 dp` to `12 dp` (Flutter's `_thickness` resolver,
///   `material_ui/scrollbar.dart:326-338`) while the thumb *color* lerps to
///   its hover color over `200 ms` (with a visible track the hover color is
///   painted immediately instead, `material_ui/scrollbar.dart:282-286`),
/// * [`crate::motion::UiMotionConfig::reduced_motion`] snaps every transition instead of
///   animating it,
/// * [`ScrollbarVisibilityMode::ThumbOnly`] pins the thumb visible (Flutter
///   `thumbVisibility: true`), and
///   [`ScrollbarVisibilityMode::ThumbAndTrack`] additionally paints the track.
///
/// The component lives on the track entity; the system reads the parent
/// [`super::state::ScrollViewState`] and [`bevy::ui::RelativeCursorPosition`] to drive it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct ScrollbarVisibility {
    /// Scroll axis of the owning view.
    pub axis: ScrollAxis,
    /// Thumb/track visibility mode (Flutter `thumbVisibility` /
    /// `trackVisibility`).
    pub mode: ScrollbarVisibilityMode,
    /// Thumb color before opacity is applied (Flutter `RawScrollbar.thumbColor`).
    pub thumb_color: Color,
    /// Thumb color while hovered (Material hover `Color.lerp` endpoint).
    ///
    /// `None` resolves to [`Self::thumb_color`] unchanged (see
    /// [`Self::resolved_hover_thumb_color`]): `RawScrollbar` has no hover
    /// darkening of its own, so the primitive default paints the same color
    /// in both states. The Material layer passes its scheme hover color
    /// explicitly.
    pub hover_thumb_color: Option<Color>,
    /// Thumb color while the native thumb is being dragged (Material
    /// `WidgetState.dragged` endpoint, painted immediately with no lerp).
    ///
    /// `None` resolves to the hover color (see
    /// [`Self::resolved_drag_thumb_color`]), so without an explicit drag
    /// color the hover endpoint is used while dragging.
    pub drag_thumb_color: Option<Color>,
    /// Whether the native scrollbar thumb is currently being dragged.
    ///
    /// Driven by the bars loop from the thumb's `ScrollbarDragState`;
    /// [`Self::painted_thumb_color`] prefers the drag color while set.
    pub dragged: bool,
    /// Linear hover-animation progress in `0.0..=1.0`
    /// (Flutter `_hoverAnimationController.value`, `200 ms`).
    pub hover_color_progress: f32,
    /// Track color before opacity is applied (Flutter `RawScrollbar.trackColor`).
    pub track_color: Color,
    /// Linear fade progress in `0.0..=1.0` (painted through an eased curve).
    pub opacity: f32,
    /// Whether the pointer currently rests over the painted scrollbar
    /// (the strip at the trailing edge — plus, while fully transparent, the
    /// discovery region around the thumb centre), *not* over the scroll
    /// content in general. Flutter's `_hoverIsActive` is exactly this
    /// predicate (`material_ui/scrollbar.dart:407-424`).
    pub hovered: bool,
    /// Seconds since the last observed scroll movement.
    pub idle_secs: f32,
    /// Fade duration in seconds (Flutter `_kScrollbarFadeDuration`).
    ///
    /// Defaults to the Material/RawScrollbar `300 ms`; override via
    /// [`Self::with_timings`] / [`Self::set_timings`] for design systems
    /// with different timings (Cupertino uses `250 ms`). A non-finite or
    /// non-positive value resolves to the default.
    pub fade_duration_secs: f32,
    /// Idle hold before the fade-out starts, in seconds (Flutter
    /// `_kScrollbarTimeToFade`).
    ///
    /// Defaults to `600 ms`; override via
    /// [`Self::with_timings`] / [`Self::set_timings`] (Cupertino uses
    /// `1200 ms`). A non-finite or non-positive value resolves to the
    /// default.
    pub time_to_fade_secs: f32,
    /// Resting cross-axis thickness in logical pixels
    /// (Flutter Material `_kScrollbarThickness`).
    pub base_thickness_px: f32,
    /// Cross-axis thickness while hovered with a visible track
    /// (Flutter Material `_kScrollbarThicknessWithTrack`); hover without a
    /// visible track keeps [`Self::base_thickness_px`].
    pub hover_thickness_px: f32,
    /// Minimum thumb length in logical pixels (Flutter `RawScrollbar.minThumbLength`).
    pub min_thumb_length_px: f32,
    /// Minimum thumb length while overscrolling, in logical pixels
    /// (Flutter `RawScrollbar.minOverscrollLength`,
    /// `widgets/scrollbar.dart:433-459`; found-scroll-sliver
    /// WP-8/SCROLL-15).
    ///
    /// `None` (the default) resolves to
    /// [`Self::min_thumb_length_px`] — Flutter's default — so the
    /// painted thumb never shrinks below the regular minimum. Set a
    /// smaller value (e.g. Cupertino's `8 dp`) to let the thumb
    /// shrink while the content is rubber-banded past an edge.
    pub min_overscroll_length_px: Option<f32>,
    /// Margin at both ends of the track axis in logical pixels
    /// (Flutter `Scrollbar.mainAxisMargin`,
    /// `widgets/scrollbar.dart:1356`; WP-8/FEHL-06).
    ///
    /// The thumb travels only within the *traversable* track
    /// (`trackLength - 2 * margin`, `widgets/scrollbar.dart:402`),
    /// inset by this much at both ends; the painted track itself
    /// keeps its padded length. Defaults to `0`.
    pub main_axis_margin_px: f32,
    /// Margin between the bar and the viewport's cross-axis edge in
    /// logical pixels (Flutter `Scrollbar.crossAxisMargin`,
    /// `widgets/scrollbar.dart:1364`; WP-8/FEHL-06).
    ///
    /// Insets the painted strip (and its thumb) from the pinned
    /// edge by this amount. Defaults to `0` (flush with the edge).
    pub cross_axis_margin_px: f32,
    /// Thumb corner radius in logical pixels (Flutter's scrollbar
    /// painter radius: `null` paints a rectangle — radius `0` —
    /// `widgets/scrollbar.dart:623-630`; found-scroll-sliver WP-9/S-19).
    ///
    /// [`Self::new`] defaults to `thickness / 2` (the stadium thumb),
    /// [`Self::new_raw`] to `0` (square). Non-finite or negative values
    /// resolve to `thickness / 2` via
    /// [`Self::resolved_corner_radius_px`].
    pub corner_radius_px: f32,
    /// Track padding at the start of the track axis in logical pixels
    /// (Flutter `Scrollbar.padding`, `widgets/scrollbar.dart:400-420`;
    /// WP-9/S-20). The track's painted length is the viewport main
    /// extent minus start/end padding, inset by the start padding.
    pub padding_start_px: f32,
    /// Track padding at the end of the track axis in logical pixels
    /// (see [`Self::padding_start_px`]).
    pub padding_end_px: f32,
    /// Viewport edge the track pins to (see [`ScrollbarSide`]; WP-9/S-20).
    pub side: ScrollbarSide,
    /// Current cross-axis thickness in logical pixels.
    pub thickness: f32,
    /// Last observed scroll offset, used to detect user movement.
    pub last_offset: Vec2,
}

impl Default for ScrollbarVisibility {
    fn default() -> Self {
        Self::new(ScrollAxis::Vertical, ScrollbarVisibilityMode::Auto)
    }
}

impl ScrollbarVisibility {
    /// Creates hidden scrollbar state for `axis`.
    ///
    /// The initial `idle_secs` starts past the time-to-fade
    /// (`SCROLLBAR_TIME_TO_FADE_SECS`) so a freshly
    /// spawned view is hidden at rest, exactly like Flutter before the first
    /// scroll notification.
    #[must_use]
    pub const fn new(axis: ScrollAxis, mode: ScrollbarVisibilityMode) -> Self {
        let opacity = if mode.thumb_visibility() { 1.0 } else { 0.0 };
        Self {
            axis,
            mode,
            thumb_color: SCROLLBAR_THUMB_COLOR,
            hover_thumb_color: None,
            drag_thumb_color: None,
            dragged: false,
            hover_color_progress: 0.0,
            track_color: SCROLLBAR_TRACK_COLOR,
            opacity,
            hovered: false,
            idle_secs: SCROLLBAR_TIME_TO_FADE_SECS,
            fade_duration_secs: SCROLLBAR_FADE_DURATION_SECS,
            time_to_fade_secs: SCROLLBAR_TIME_TO_FADE_SECS,
            base_thickness_px: SCROLLBAR_THICKNESS_PX,
            hover_thickness_px: SCROLLBAR_HOVER_THICKNESS_PX,
            min_thumb_length_px: SCROLLBAR_MIN_THUMB_LENGTH_PX,
            min_overscroll_length_px: None,
            main_axis_margin_px: 0.0,
            cross_axis_margin_px: 0.0,
            corner_radius_px: SCROLLBAR_THICKNESS_PX / 2.0,
            padding_start_px: 0.0,
            padding_end_px: 0.0,
            side: ScrollbarSide::End,
            thickness: SCROLLBAR_THICKNESS_PX,
            last_offset: Vec2::ZERO,
        }
    }

    /// Overrides the resting and hovered thumb thickness in logical pixels
    /// (Flutter `RawScrollbar.thickness` through the scrollbar theme).
    ///
    /// Non-finite or non-positive values keep the default for that state. The
    /// hover thickness is never allowed below the resting thickness.
    #[must_use]
    pub const fn with_thickness(mut self, base_px: f32, hover_px: f32) -> Self {
        if base_px.is_finite() && base_px > 0.0 {
            self.base_thickness_px = base_px;
            self.thickness = base_px;
        }
        if hover_px.is_finite() && hover_px > 0.0 {
            self.hover_thickness_px = hover_px.max(self.base_thickness_px);
        }
        self
    }

    /// Overrides the fade duration and idle time-to-fade in seconds.
    ///
    /// Non-finite or non-positive values keep the current value for that
    /// timing. The defaults (`300 ms` / `600 ms`) keep the Material
    /// behaviour; other design systems pass their own (Cupertino:
    /// `0.250` / `1.200`).
    #[must_use]
    pub const fn with_timings(mut self, fade_secs: f32, time_to_fade_secs: f32) -> Self {
        self.set_timings(fade_secs, time_to_fade_secs);
        self
    }

    /// Sets the fade duration and idle time-to-fade in seconds (see
    /// [`Self::with_timings`]).
    ///
    /// When the state is already hidden at rest (`idle_secs` at or past the
    /// old time-to-fade), the idle timer moves to the new threshold so the
    /// bar stays hidden rather than suddenly counting as "recently active"
    /// against a longer hold.
    pub const fn set_timings(&mut self, fade_secs: f32, time_to_fade_secs: f32) {
        let old_time_to_fade =
            sanitized_timing(self.time_to_fade_secs, SCROLLBAR_TIME_TO_FADE_SECS);
        if fade_secs.is_finite() && fade_secs > 0.0 {
            self.fade_duration_secs = fade_secs;
        }
        if time_to_fade_secs.is_finite() && time_to_fade_secs > 0.0 {
            if self.idle_secs >= old_time_to_fade {
                self.idle_secs = time_to_fade_secs;
            }
            self.time_to_fade_secs = time_to_fade_secs;
        }
    }

    /// Fade duration after resolution: the configured value when finite and
    /// positive, otherwise the Flutter default.
    #[must_use]
    pub const fn resolved_fade_duration_secs(&self) -> f32 {
        sanitized_timing(self.fade_duration_secs, SCROLLBAR_FADE_DURATION_SECS)
    }

    /// Idle time-to-fade after resolution (see
    /// [`Self::resolved_fade_duration_secs`]).
    #[must_use]
    pub const fn resolved_time_to_fade_secs(&self) -> f32 {
        sanitized_timing(self.time_to_fade_secs, SCROLLBAR_TIME_TO_FADE_SECS)
    }

    /// Overrides the thumb and track colors (Flutter `RawScrollbar.thumbColor`
    /// and `trackColor`).
    ///
    /// Also resets the hover and drag thumb colors to their default
    /// resolutions ([`Self::resolved_hover_thumb_color`] /
    /// [`Self::resolved_drag_thumb_color`]): a theme-configured thumb color
    /// is both endpoints of Flutter's hover `Color.lerp`.
    #[must_use]
    pub const fn with_colors(mut self, thumb: Color, track: Color) -> Self {
        self.thumb_color = thumb;
        self.hover_thumb_color = None;
        self.drag_thumb_color = None;
        self.track_color = track;
        self
    }

    /// Overrides the hovered thumb color (the Material hover `Color.lerp`
    /// endpoint, `material/scrollbar.dart:262-266`).
    #[must_use]
    pub const fn with_hover_thumb_color(mut self, hover: Color) -> Self {
        self.hover_thumb_color = Some(hover);
        self
    }

    /// Overrides the dragged thumb color (the Material
    /// `WidgetState.dragged` endpoint, `material_ui/scrollbar.dart:264,278-280`).
    #[must_use]
    pub const fn with_drag_thumb_color(mut self, drag: Color) -> Self {
        self.drag_thumb_color = Some(drag);
        self
    }

    /// Creates hidden scrollbar state with Flutter's `RawScrollbar`
    /// primitive defaults (WP-9/S-19): `6 dp` thickness
    /// ([`RAW_SCROLLBAR_THICKNESS_DP`], resting and hovered),
    /// `18 dp` minimum thumb length ([`RAW_SCROLLBAR_MIN_THUMB_DP`]) and
    /// square corners (radius `0`, Flutter's `null`-radius rectangle,
    /// `widgets/scrollbar.dart:623-630`) — instead of the Material
    /// `8 dp`/`48 dp`/stadium defaults [`Self::new`] keeps for
    /// compatibility. This is the foundation overlay's own default
    /// since WP-9; design-system layers pass their Material/Cupertino
    /// values explicitly.
    #[must_use]
    pub const fn new_raw(axis: ScrollAxis, mode: ScrollbarVisibilityMode) -> Self {
        let mut state = Self::new(axis, mode);
        state.base_thickness_px = RAW_SCROLLBAR_THICKNESS_DP;
        state.hover_thickness_px = RAW_SCROLLBAR_THICKNESS_DP;
        state.thickness = RAW_SCROLLBAR_THICKNESS_DP;
        state.min_thumb_length_px = RAW_SCROLLBAR_MIN_THUMB_DP;
        state.corner_radius_px = 0.0;
        state
    }

    /// Overrides the thumb corner radius in logical pixels (WP-9/S-19).
    ///
    /// Non-finite or negative values keep the current value.
    #[must_use]
    pub const fn with_corner_radius(mut self, radius_px: f32) -> Self {
        if radius_px.is_finite() && radius_px >= 0.0 {
            self.corner_radius_px = radius_px;
        }
        self
    }

    /// Corner radius after resolution: the configured value when finite
    /// and non-negative, otherwise half the current thickness (the
    /// stadium default of [`Self::new`]).
    #[must_use]
    pub const fn resolved_corner_radius_px(&self) -> f32 {
        if self.corner_radius_px.is_finite() && self.corner_radius_px >= 0.0 {
            self.corner_radius_px
        } else {
            self.thickness * 0.5
        }
    }

    /// Overrides the track padding at both ends of the track axis in
    /// logical pixels (Flutter `Scrollbar.padding`; WP-9/S-20).
    ///
    /// Non-finite or negative values on an end keep `0` for that end.
    #[must_use]
    pub const fn with_track_padding(mut self, start_px: f32, end_px: f32) -> Self {
        self.padding_start_px = sanitized_padding(start_px);
        self.padding_end_px = sanitized_padding(end_px);
        self
    }

    /// Sets the viewport edge the track pins to (WP-9/S-20).
    #[must_use]
    pub const fn with_side(mut self, side: ScrollbarSide) -> Self {
        self.side = side;
        self
    }

    /// Track padding `(start, end)` after resolution: each end is the
    /// configured value when finite and non-negative, otherwise `0`.
    #[must_use]
    pub const fn resolved_track_padding(&self) -> (f32, f32) {
        (
            sanitized_padding(self.padding_start_px),
            sanitized_padding(self.padding_end_px),
        )
    }

    /// Painted track length for a viewport main extent: the extent
    /// minus both paddings, clamped at `0` (WP-9/S-20).
    #[must_use]
    pub const fn track_length_px(&self, viewport_main_px: f32) -> f32 {
        let (start, end) = self.resolved_track_padding();
        let length = viewport_main_px - (start + end);
        if length.is_finite() && length > 0.0 {
            length
        } else {
            0.0
        }
    }

    /// Hover thumb color after resolution: the explicit
    /// [`Self::hover_thumb_color`] if set, otherwise [`Self::thumb_color`]
    /// unchanged — `RawScrollbar` paints one color in every state, so the
    /// primitive default has no hover darkening. (Previously the default
    /// raised the alpha to `1.0`, which no Flutter layer does.)
    #[must_use]
    pub fn resolved_hover_thumb_color(&self) -> Color {
        self.hover_thumb_color.unwrap_or(self.thumb_color)
    }

    /// Dragged thumb color after resolution: the explicit
    /// [`Self::drag_thumb_color`] if set, otherwise the hover color. The
    /// Material layer passes its scheme drag color explicitly; without one,
    /// the hover endpoint is used while dragging.
    #[must_use]
    pub fn resolved_drag_thumb_color(&self) -> Color {
        self.drag_thumb_color
            .unwrap_or_else(|| self.resolved_hover_thumb_color())
    }

    /// Thumb color before fade opacity is applied, lerping in returned
    /// sRGB space between the idle and hover colors by
    /// [`Self::hover_color_progress`] (Flutter's hover `Color.lerp`).
    ///
    /// While [`Self::dragged`] the drag color wins immediately (Flutter's
    /// `WidgetState.dragged` branch resolves before the track branch,
    /// `material_ui/scrollbar.dart:278-280`). With a visible track Flutter
    /// ignores the hover animation and paints the hover color immediately —
    /// hovered or not (`material_ui/scrollbar.dart:282-286`); that case
    /// resolves to the hover endpoint directly.
    #[must_use]
    pub fn painted_thumb_color(&self) -> Color {
        if self.dragged {
            return self.resolved_drag_thumb_color();
        }
        let hover = self.resolved_hover_thumb_color();
        let progress = if self.mode.track_visibility() {
            1.0
        } else if self.hover_color_progress.is_finite() {
            self.hover_color_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        lerp_srgba(self.thumb_color, hover, progress)
    }

    /// Overrides the minimum thumb length in logical pixels
    /// (Flutter `RawScrollbar.minThumbLength`).
    ///
    /// Non-finite or negative values keep the default.
    #[must_use]
    pub const fn with_min_thumb_length(mut self, length_px: f32) -> Self {
        if length_px.is_finite() && length_px >= 0.0 {
            self.min_thumb_length_px = length_px;
        }
        self
    }

    /// Overrides the minimum thumb length while overscrolling in
    /// logical pixels (Flutter `RawScrollbar.minOverscrollLength`;
    /// WP-8/SCROLL-15).
    ///
    /// `None` restores the Flutter default (resolve to
    /// [`Self::min_thumb_length_px`]). A non-finite or negative
    /// `Some` value is sanitized to `None`; a value above the
    /// regular minimum resolves down to it (see
    /// [`Self::resolved_min_overscroll_length_px`]).
    #[must_use]
    pub const fn with_min_overscroll_length(mut self, length_px: Option<f32>) -> Self {
        self.min_overscroll_length_px = match length_px {
            Some(value) if value.is_finite() && value >= 0.0 => Some(value),
            _ => None,
        };
        self
    }

    /// Minimum thumb length after resolution: the configured value
    /// when finite and non-negative, otherwise `0` (no minimum).
    #[must_use]
    pub const fn resolved_min_thumb_length_px(&self) -> f32 {
        if self.min_thumb_length_px.is_finite() && self.min_thumb_length_px >= 0.0 {
            self.min_thumb_length_px
        } else {
            0.0
        }
    }

    /// Minimum thumb length while overscrolling after resolution:
    /// the configured value (finite, non-negative, never above the
    /// regular minimum), or the regular minimum when unset/invalid
    /// (Flutter's `minOverscrollLength ?? minThumbLength`).
    #[must_use]
    pub const fn resolved_min_overscroll_length_px(&self) -> f32 {
        let min_thumb = self.resolved_min_thumb_length_px();
        match self.min_overscroll_length_px {
            Some(value) if value.is_finite() && value >= 0.0 => value.min(min_thumb),
            _ => min_thumb,
        }
    }

    /// Overrides the main-axis margin at both track ends in logical
    /// pixels (Flutter `Scrollbar.mainAxisMargin`; WP-8/FEHL-06).
    ///
    /// Non-finite or negative values resolve to `0`.
    #[must_use]
    pub const fn with_main_axis_margin(mut self, margin_px: f32) -> Self {
        self.main_axis_margin_px = sanitized_padding(margin_px);
        self
    }

    /// Overrides the cross-axis margin from the pinned viewport
    /// edge in logical pixels (Flutter `Scrollbar.crossAxisMargin`;
    /// WP-8/FEHL-06).
    ///
    /// Non-finite or negative values resolve to `0`.
    #[must_use]
    pub const fn with_cross_axis_margin(mut self, margin_px: f32) -> Self {
        self.cross_axis_margin_px = sanitized_padding(margin_px);
        self
    }

    /// Main-axis margin after resolution: the configured value when
    /// finite and non-negative, otherwise `0`.
    #[must_use]
    pub const fn resolved_main_axis_margin_px(&self) -> f32 {
        sanitized_padding(self.main_axis_margin_px)
    }

    /// Cross-axis margin after resolution (see
    /// [`Self::resolved_main_axis_margin_px`]).
    #[must_use]
    pub const fn resolved_cross_axis_margin_px(&self) -> f32 {
        sanitized_padding(self.cross_axis_margin_px)
    }

    /// Traversable track length for a viewport main extent: the
    /// padded track length minus both main-axis margins, clamped
    /// at `0` (Flutter `_traversableTrackExtent`,
    /// `widgets/scrollbar.dart:402`; WP-8/FEHL-06).
    #[must_use]
    pub const fn traversable_track_length_px(&self, viewport_main_px: f32) -> f32 {
        let length = 2.0f32.mul_add(
            -self.resolved_main_axis_margin_px(),
            self.track_length_px(viewport_main_px),
        );
        if length.is_finite() && length > 0.0 {
            length
        } else {
            0.0
        }
    }

    /// Painted thumb geometry for `state` — the single source the
    /// sync paint, the track-tap centre, and the thumb-drag ratio
    /// all read (WP-8/SCROLL-15, S-04).
    ///
    /// Returns `(thumbExtent / traversableTrack, normalizedOffset)`
    /// from
    /// [`super::state::ScrollViewState::thumb_fraction_and_offset_for_with_min`]
    /// with this bar's resolved minima and traversable length; the
    /// normalized offset is unmirrored pixels space (callers mirror
    /// for reversed paint exactly as the sync pass always has).
    #[must_use]
    pub fn painted_thumb_fraction_and_offset(
        &self,
        state: &super::state::ScrollViewState,
    ) -> (f32, f32) {
        let max_offset = state.finite_max_offset();
        let horizontal = self.axis == ScrollAxis::Horizontal
            || (self.axis == ScrollAxis::Both && max_offset.x > max_offset.y);
        let viewport_main = if horizontal {
            state.viewport_extent.x
        } else {
            state.viewport_extent.y
        };
        state.thumb_fraction_and_offset_for_with_min(
            self.axis,
            self.resolved_min_thumb_length_px(),
            Some(self.resolved_min_overscroll_length_px()),
            self.traversable_track_length_px(viewport_main),
        )
    }

    /// Whether the thumb should currently be fully opaque.
    ///
    /// `scrollable` is `false` when the content fits the viewport; Flutter hides
    /// the bar entirely in that case (`widgets/scrollbar.dart:2019-2028`).
    #[must_use]
    pub fn target_opacity(&self, scrollable: bool) -> f32 {
        if !scrollable {
            0.0
        } else if self.mode.thumb_visibility()
            || self.hovered
            || self.dragged
            || self.idle_secs < self.resolved_time_to_fade_secs()
        {
            1.0
        } else {
            0.0
        }
    }

    /// Eased opacity actually painted into the thumb and track colors.
    ///
    /// [`Self::opacity`] is the linear `AnimationController` value of
    /// Flutter's fade controller (`300 ms`); the painted value runs it
    /// through `Curves.fastOutSlowIn` in both directions
    /// (`fastOutSlowIn(0.5) ≈ 0.7756`): Flutter's fade controller uses a
    /// `CurvedAnimation` without a `reverseCurve` (`scrollbar.dart`), so the
    /// same curve is retraced while fading out (`animations.dart`:
    /// "If this field is null, uses `curve` in both directions").
    #[must_use]
    pub fn eased_opacity(&self) -> f32 {
        let t = if self.opacity.is_finite() {
            self.opacity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        fast_out_slow_in(t)
    }

    /// Updates the fade and hover animations by `dt_secs`.
    ///
    /// `scrolled` resets the idle timer (any movement makes the bar appear),
    /// `hovered` — the pointer over the painted scrollbar strip, see
    /// [`Self::hovered`] — reveals the thumb, switches its thickness
    /// instantly to the resolved hover thickness *when the track is
    /// visible*, and starts the `200 ms` thumb-color lerp, and `scrollable`
    /// drives the hidden-at-rest rule. With `reduced_motion` the fade and
    /// color snap to their targets immediately (the thickness is instant
    /// either way), matching the crate-wide accessibility contract. The
    /// fade/hold durations are this state's configured timings
    /// ([`Self::with_timings`], Material defaults).
    ///
    /// This legacy entry point takes no `dragging` input and leaves
    /// [`Self::dragged`] untouched for the caller to drive; use
    /// [`Self::advance_with_state`] when the drag state should be an
    /// explicit input. Behaviour for existing callers is unchanged.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "public update API mirroring Flutter's scrollbar state inputs; each flag is read independently"
    )]
    pub fn advance(
        &mut self,
        dt_secs: f32,
        scrolled: bool,
        hovered: bool,
        scrollable: bool,
        reduced_motion: bool,
    ) {
        self.advance_inner(dt_secs, scrolled, hovered, None, scrollable, reduced_motion);
    }

    /// Updates the fade and hover animations by `dt_secs`, taking an
    /// explicit `dragging` input (see [`ScrollbarAdvance`]).
    ///
    /// Dragging resets the idle timer (a thumb drag cancels the pending
    /// fade-out, like Flutter's `handleThumbPressStart`), pins the target
    /// opacity while active via [`Self::dragged`], and sets
    /// [`Self::dragged`] from the input so
    /// [`Self::painted_thumb_color`] resolves the drag endpoint for the
    /// duration. Thickness is unchanged: it still switches instantly by
    /// the hover/track rule, so hosts that animate a dragged thickness
    /// (Cupertino's `3 dp → 8 dp` resize) animate it locally around the
    /// opacity this method drives.
    pub fn advance_with_state(&mut self, dt_secs: f32, input: ScrollbarAdvance) {
        self.advance_inner(
            dt_secs,
            input.scrolled,
            input.hovered,
            Some(input.dragging),
            input.scrollable,
            input.reduced_motion,
        );
    }

    /// Shared advance core. `dragging: None` is the legacy path: the
    /// [`Self::dragged`] field is left exactly as the caller set it (the
    /// built-in sync system sets it from the thumb's drag state and folds
    /// the drag into `scrolled`), so existing callers see no change.
    #[allow(
        clippy::fn_params_excessive_bools,
        reason = "private core shared by the legacy and dragging-aware entry points; each flag is read independently"
    )]
    fn advance_inner(
        &mut self,
        dt_secs: f32,
        scrolled: bool,
        hovered: bool,
        dragging: Option<bool>,
        scrollable: bool,
        reduced_motion: bool,
    ) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(1.0)
        } else {
            0.0
        };

        if let Some(dragging) = dragging {
            self.dragged = dragging;
        }
        self.hovered = hovered;
        if hovered || scrolled || dragging.unwrap_or(false) {
            // Hovering (or dragging) cancels the pending fade-out; leaving
            // hover starts a fresh hold, matching `_maybeStartFadeoutTimer`.
            self.idle_secs = 0.0;
        } else {
            self.idle_secs = (self.idle_secs + dt).min(self.resolved_time_to_fade_secs() * 2.0);
        }

        let target = self.target_opacity(scrollable);
        // Flutter `_thickness` (`material_ui/scrollbar.dart:326-338`): the
        // thick hover value applies only while hovered *and* the track is
        // visible; every other state resolves to the resting thickness.
        let target_thickness = if hovered && self.mode.track_visibility() {
            self.hover_thickness_px
        } else {
            self.base_thickness_px
        };
        let hover_target = if hovered { 1.0 } else { 0.0 };

        // Flutter resolves the thickness from the current widget states on
        // every build (`_thickness.resolve(_states)`): it switches
        // instantly, with no animation. Only the thumb *color* lerps.
        self.thickness = target_thickness;

        if reduced_motion {
            self.opacity = target;
            self.hover_color_progress = hover_target;
            return;
        }

        self.opacity = move_towards(
            self.opacity,
            target,
            dt / self.resolved_fade_duration_secs(),
        );

        // The `_hoverAnimationController` is a plain linear controller over
        // 200 ms; `Color.lerp` by its value does the easing work.
        self.hover_color_progress = move_towards(
            self.hover_color_progress,
            hover_target,
            dt / SCROLLBAR_HOVER_DURATION_SECS,
        );
    }
}

//! Built-in scrollbar overlay spawning (split from `scrollbar.rs` for
//! found-scroll-sliver WP-9): the [`ScrollbarSpec`] builder passthrough
//! plus the overlay spawn with its own track-tap and thumb-drag
//! observers.
//!
//! Since WP-9/S-21 the spawned bar deliberately carries **no** Bevy
//! native [`bevy::ui_widgets::Scrollbar`]/
//! [`bevy::ui_widgets::ScrollbarThumb`] components: the native widget's
//! global observers page the full viewport instantly on a track tap
//! and write `ScrollPosition` directly (clamped, no rubber, no release
//! fling) on thumb drags, and observer propagation order cannot
//! reliably suppress them from entity observers. The foundation owns
//! the interaction instead: the track tap pages `80 %` of the viewport
//! over `100 ms` with `EaseInOut` (Flutter `Scrollbar` track tap,
//! `widgets/scrollbar.dart:1922-1959`) through
//! [`ScrollViewState::animate_to`], the thumb drag drives the owner
//! through `apply_user_offset` (rubber past the edges under bouncing
//! physics), and the release seeds a fling through the drag gates.
//! Thumb geometry is written by the sync pass's `paint_thumbs` from
//! [`ScrollViewState::thumb_fraction_and_offset_for_with_min`] —
//! host-built bars that keep the native components are unaffected.
//! Since WP-8 the drag ratio follows Flutter's `getTrackToScroll`
//! over the painted thumb length, and a desktop
//! [`super::config::ScrollPlatform`] clamps the drag target into
//! range and releases at velocity zero (SCROLL-14/S-04/S-06).

use super::config::ScrollConfig;
use super::config::ScrollPlatform;
use super::constants::DRAG_SLOP_PX;
use super::constants::DRAG_VELOCITY_HISTORY_SIZE;
use super::constants::RAW_SCROLLBAR_MIN_THUMB_DP;
use super::constants::RAW_SCROLLBAR_THICKNESS_DP;
use super::constants::SCROLLBAR_THUMB_COLOR;
use super::constants::SCROLLBAR_TRACK_COLOR;
use super::constants::SCROLLBAR_TRACK_Z_INDEX;
use super::drag::ScrollPanTracker;
use super::drag::estimate_velocity;
use super::drag::fling_axis_velocity;
use super::fixed_extent::FixedExtentSnap;
use super::page_snap::PageSnap;
use super::physics::ScrollAxis;
use super::scrollbar::ScrollViewScrollbarThumb;
use super::scrollbar::ScrollViewScrollbarTrack;
use super::scrollbar::ScrollbarSide;
use super::scrollbar::ScrollbarVisibility;
use super::scrollbar::ScrollbarVisibilityMode;
use super::state::ScrollViewState;
use crate::core::UiStyle;
use crate::motion::EasingCurve;
use crate::motion::UiMotionConfig;
use bevy::color::Alpha;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::Commands;
use bevy::ecs::system::Query;
use bevy::ecs::system::Res;
use bevy::math::BVec2;
use bevy::math::Vec2;
use bevy::picking::events::PointerCancel;
use bevy::picking::events::PointerDrag;
use bevy::picking::events::PointerDragEnd;
use bevy::picking::events::PointerDragStart;
use bevy::picking::events::PointerPress;
use bevy::time::Time;
use bevy::ui::BackgroundColor;
use bevy::ui::BorderRadius;
use bevy::ui::ComputedNode;
use bevy::ui::ComputedUiRenderTargetInfo;
use bevy::ui::IgnoreScroll;
use bevy::ui::Node;
use bevy::ui::PositionType;
use bevy::ui::UiGlobalTransform;
use bevy::ui::UiScale;
use bevy::ui::Val;
use bevy::ui::ZIndex;
use bevy::ui_widgets::ScrollbarDragState;

/// Built-in scrollbar overlay options shared by [`super::view::ScrollView`] and
/// [`super::virtual_list::VirtualListView`], so both builders apply the same
/// visibility/thickness/color/page-snap/always-scrollable rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScrollbarSpec {
    /// Whether the overlay is spawned.
    pub(super) show: bool,
    /// Thumb/track visibility mode (Flutter `thumbVisibility` /
    /// `trackVisibility`).
    pub(super) mode: ScrollbarVisibilityMode,
    /// Resting and hovered thickness in logical pixels.
    pub(super) thickness: (f32, f32),
    /// Thumb and track colors.
    pub(super) colors: (Color, Color),
    /// Hovered thumb color, if overridden.
    pub(super) hover_color: Option<Color>,
    /// Dragged thumb color, if overridden.
    pub(super) drag_color: Option<Color>,
    /// Minimum thumb length in logical pixels.
    pub(super) min_thumb_length: f32,
    /// Minimum thumb length while overscrolling (`None` resolves
    /// to `min_thumb_length`).
    pub(super) min_overscroll_length: Option<f32>,
    /// Main-axis margin at both track ends in logical pixels.
    pub(super) main_axis_margin: f32,
    /// Cross-axis margin from the pinned edge in logical pixels.
    pub(super) cross_axis_margin: f32,
    /// Thumb corner radius override (`None` keeps the raw square default).
    pub(super) corner_radius: Option<f32>,
    /// Track padding `(start, end)` along the track axis.
    pub(super) padding: (f32, f32),
    /// Viewport edge the track pins to.
    pub(super) side: ScrollbarSide,
    /// Optional page-snapping configuration.
    pub(super) page_snap: Option<PageSnap>,
    /// Optional fixed-extent snapping configuration (wins over
    /// `page_snap` when both are set).
    pub(super) fixed_extent_snap: Option<FixedExtentSnap>,
    /// Whether the view accepts user scrolling even when its content fits.
    pub(super) always_scrollable: bool,
}

impl ScrollbarSpec {
    /// Default options: no overlay, `RawScrollbar` primitive defaults
    /// (WP-9/S-19: `6 dp` thickness, `18 dp` min thumb, square corners).
    #[must_use]
    pub(super) const fn new() -> Self {
        Self {
            show: false,
            mode: ScrollbarVisibilityMode::Auto,
            thickness: (RAW_SCROLLBAR_THICKNESS_DP, RAW_SCROLLBAR_THICKNESS_DP),
            colors: (SCROLLBAR_THUMB_COLOR, SCROLLBAR_TRACK_COLOR),
            hover_color: None,
            drag_color: None,
            min_thumb_length: RAW_SCROLLBAR_MIN_THUMB_DP,
            min_overscroll_length: None,
            main_axis_margin: 0.0,
            cross_axis_margin: 0.0,
            corner_radius: None,
            padding: (0.0, 0.0),
            side: ScrollbarSide::End,
            page_snap: None,
            fixed_extent_snap: None,
            always_scrollable: false,
        }
    }

    /// Enables or disables the overlay.
    #[must_use]
    pub(super) const fn show_scrollbar(mut self, show: bool) -> Self {
        self.show = show;
        self
    }

    /// Pins the thumb visible; also enables the overlay.
    #[must_use]
    pub(super) const fn thumb_visibility(mut self, visible: bool) -> Self {
        self.mode = self.mode.with_thumb_visibility(visible);
        if visible {
            self.show = true;
        }
        self
    }

    /// Paints the track with the thumb; also pins the thumb visible and enables the overlay.
    #[must_use]
    pub(super) const fn track_visibility(mut self, visible: bool) -> Self {
        self.mode = self.mode.with_track_visibility(visible);
        if visible {
            self.show = true;
        }
        self
    }

    /// Sets resting and hovered thickness in logical pixels.
    #[must_use]
    pub(super) const fn thickness(mut self, base_px: f32, hover_px: f32) -> Self {
        self.thickness = (base_px, hover_px);
        self
    }

    /// Sets thumb and track colors.
    #[must_use]
    pub(super) const fn colors(mut self, thumb: Color, track: Color) -> Self {
        self.colors = (thumb, track);
        self
    }

    /// Sets the hovered thumb color.
    #[must_use]
    pub(super) const fn hover_color(mut self, hover: Color) -> Self {
        self.hover_color = Some(hover);
        self
    }

    /// Sets the dragged thumb color.
    #[must_use]
    pub(super) const fn drag_color(mut self, drag: Color) -> Self {
        self.drag_color = Some(drag);
        self
    }

    /// Sets the minimum thumb length in logical pixels.
    #[must_use]
    pub(super) const fn min_thumb_length(mut self, length_px: f32) -> Self {
        self.min_thumb_length = length_px;
        self
    }

    /// Sets the minimum thumb length while overscrolling
    /// (`None` resolves to the regular minimum; WP-8/SCROLL-15).
    #[must_use]
    pub(super) const fn min_overscroll_length(mut self, length_px: Option<f32>) -> Self {
        self.min_overscroll_length = length_px;
        self
    }

    /// Sets the main-axis margin at both track ends (WP-8/FEHL-06).
    #[must_use]
    pub(super) const fn main_axis_margin(mut self, margin_px: f32) -> Self {
        self.main_axis_margin = margin_px;
        self
    }

    /// Sets the cross-axis margin from the pinned edge
    /// (WP-8/FEHL-06).
    #[must_use]
    pub(super) const fn cross_axis_margin(mut self, margin_px: f32) -> Self {
        self.cross_axis_margin = margin_px;
        self
    }

    /// Sets the thumb corner radius in logical pixels (WP-9/S-19).
    #[must_use]
    pub(super) const fn corner_radius(mut self, radius_px: f32) -> Self {
        self.corner_radius = Some(radius_px);
        self
    }

    /// Sets the track padding at both ends of the track axis (WP-9/S-20).
    #[must_use]
    pub(super) const fn padding(mut self, start_px: f32, end_px: f32) -> Self {
        self.padding = (start_px, end_px);
        self
    }

    /// Sets the viewport edge the track pins to (WP-9/S-20).
    #[must_use]
    pub(super) const fn side(mut self, side: ScrollbarSide) -> Self {
        self.side = side;
        self
    }

    /// Enables page snapping with an explicit page extent.
    #[must_use]
    pub(super) const fn page_snap(mut self, page_extent_px: f32) -> Self {
        self.page_snap = Some(PageSnap::new(page_extent_px));
        self
    }

    /// Enables page snapping with a fully-built [`PageSnap`] configuration.
    #[must_use]
    pub(super) const fn with_page_snap(mut self, snap: PageSnap) -> Self {
        self.page_snap = Some(snap);
        self
    }

    /// Enables fixed-extent snapping with a fully-built
    /// [`FixedExtentSnap`] configuration.
    #[must_use]
    pub(super) const fn with_fixed_extent_snap(mut self, snap: FixedExtentSnap) -> Self {
        self.fixed_extent_snap = Some(snap);
        self
    }

    /// Accepts user scrolling even when the content fits the viewport.
    #[must_use]
    pub(super) const fn always_scrollable(mut self, always_scrollable: bool) -> Self {
        self.always_scrollable = always_scrollable;
        self
    }

    /// Builds the runtime visibility state for single-axis `axis`,
    /// seeding `last_offset`.
    #[must_use]
    pub(super) const fn build(self, axis: ScrollAxis, last_offset: Vec2) -> ScrollbarVisibility {
        let mut visibility = ScrollbarVisibility::new_raw(axis, self.mode)
            .with_thickness(self.thickness.0, self.thickness.1)
            .with_colors(self.colors.0, self.colors.1)
            .with_min_thumb_length(self.min_thumb_length)
            .with_min_overscroll_length(self.min_overscroll_length)
            .with_main_axis_margin(self.main_axis_margin)
            .with_cross_axis_margin(self.cross_axis_margin)
            .with_track_padding(self.padding.0, self.padding.1)
            .with_side(self.side);
        if let Some(radius) = self.corner_radius {
            visibility = visibility.with_corner_radius(radius);
        }
        if let Some(hover_color) = self.hover_color {
            visibility = visibility.with_hover_thumb_color(hover_color);
        }
        if let Some(drag_color) = self.drag_color {
            visibility = visibility.with_drag_thumb_color(drag_color);
        }
        visibility.last_offset = last_offset;
        visibility
    }
}

impl Default for ScrollbarSpec {
    fn default() -> Self {
        Self::new()
    }
}

/// Per-thumb drag bookkeeping: the owner offset at drag start.
///
/// The native `ScrollbarDragState` cannot hold it (its drag origin is
/// private). The pointer→offset ratio is deliberately *not* frozen
/// here since WP-8/S-04: every drag event re-derives it from the
/// current state and the currently painted thumb length (Flutter's
/// `getTrackToScroll`, `widgets/scrollbar.dart:674-679`).
///
/// Host-built bars that reuse
/// [`register_scrollbar_thumb_drag_observers`] carry one instance on
/// the thumb (WP-23-9/CUP-05: the Cupertino bar).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct ScrollbarThumbDrag {
    origin_offset: Vec2,
}

/// Direction of a track tap relative to the thumb centre: `+1.0` pages
/// towards the end (click past the thumb), `-1.0` towards the start,
/// `0.0` exactly on the centre (Flutter compares the tap position
/// against the thumb rect, `widgets/scrollbar.dart:1922-1959`).
const fn track_tap_direction(click_fraction: f32, thumb_center_fraction: f32) -> f32 {
    if click_fraction > thumb_center_fraction {
        1.0
    } else if click_fraction < thumb_center_fraction {
        -1.0
    } else {
        0.0
    }
}

/// Main-axis component of `value` for a single-axis bar.
const fn main_component(axis: ScrollAxis, value: Vec2) -> f32 {
    match axis {
        ScrollAxis::Horizontal => value.x,
        _ => value.y,
    }
}

/// Vector carrying only the main-axis component of `value`.
const fn main_vector(axis: ScrollAxis, value: Vec2) -> Vec2 {
    match axis {
        ScrollAxis::Horizontal => Vec2::new(value.x, 0.0),
        _ => Vec2::new(0.0, value.y),
    }
}

/// Spawns the fixed track and thumb overlay for a scrolled container.
///
/// The track carries [`ScrollViewScrollbarTrack`] and is pickable for the
/// foundation's own track-tap observer; the thumb is an ordinary
/// absolutely-positioned [`Node`] child (sized/positioned by the sync
/// pass's `paint_thumbs` percent geometry) carrying the
/// [`ScrollViewScrollbarThumb`] marker plus the drag bookkeeping components.
/// Both start fully transparent unless the visibility mode pins the
/// thumb: Flutter's `RawScrollbar` is invisible at rest and only fades
/// in on scroll or hover.
pub(super) fn spawn_scrollbar(
    commands: &mut Commands,
    parent: Entity,
    axis: ScrollAxis,
    visibility: ScrollbarVisibility,
) {
    let opacity = visibility.eased_opacity();
    let track_alpha = if visibility.mode.track_visibility() {
        visibility.track_color.alpha() * opacity
    } else {
        0.0
    };
    let painted_thumb_color = visibility.painted_thumb_color();
    let thumb_alpha = painted_thumb_color.alpha() * opacity;
    let (padding_start, _padding_end) = visibility.resolved_track_padding();
    // WP-8/FEHL-06: the cross-axis margin insets the whole strip
    // from its pinned edge (the sync pass's `pin_track_geometry`
    // re-pins it every frame for live edits).
    let cross_margin = visibility.resolved_cross_axis_margin_px();
    let radius = visibility.resolved_corner_radius_px();

    // Deliberately **no** `GlobalZIndex` (see git history / module docs
    // of `sync`): the local `ZIndex` only lifts the bar above this
    // view's own scroll content.
    //
    // `height`/`width` are percentages of the viewport instead of relying on
    // `top` + `bottom` stretch, so the track always spans exactly the visible
    // viewport even when the scroll container's content is taller than it;
    // the sync pass then pins the painted length to the padded extent.
    let mut track_style = UiStyle {
        position_type: PositionType::Absolute,
        z_index: Some(ZIndex(SCROLLBAR_TRACK_Z_INDEX)),
        background: Some(visibility.track_color.with_alpha(track_alpha)),
        ..UiStyle::default()
    };

    if axis == ScrollAxis::Horizontal {
        track_style.left = Val::Px(padding_start);
        match visibility.side {
            ScrollbarSide::Start => track_style.top = Val::Px(cross_margin),
            ScrollbarSide::End => track_style.bottom = Val::Px(cross_margin),
        }
        track_style.width = Val::Percent(100.0);
        track_style.height = Val::Px(visibility.base_thickness_px);
    } else {
        track_style.top = Val::Px(padding_start);
        match visibility.side {
            ScrollbarSide::Start => track_style.left = Val::Px(cross_margin),
            ScrollbarSide::End => track_style.right = Val::Px(cross_margin),
        }
        track_style.height = Val::Percent(100.0);
        track_style.width = Val::Px(visibility.base_thickness_px);
    }

    let track = track_style.spawn_node_entity(commands, Some(parent));
    commands.entity(track).insert((
        ScrollViewScrollbarTrack,
        visibility,
        // Keep the track pinned to the viewport while the content scrolls.
        IgnoreScroll(BVec2::TRUE),
    ));

    // The thumb is a plain node: `paint_thumbs` writes its main-axis
    // percent size/position from the owner state each sync pass, the
    // bars loop paints color/radius/cross thickness.
    let mut thumb_node = Node {
        position_type: PositionType::Absolute,
        border_radius: BorderRadius::all(Val::Px(radius)),
        ..Node::default()
    };
    if axis == ScrollAxis::Horizontal {
        thumb_node.left = Val::Percent(0.0);
        thumb_node.top = Val::Px(0.0);
        thumb_node.width = Val::Percent(100.0);
        thumb_node.height = Val::Px(visibility.base_thickness_px);
    } else {
        thumb_node.top = Val::Percent(0.0);
        thumb_node.left = Val::Px(0.0);
        thumb_node.height = Val::Percent(100.0);
        thumb_node.width = Val::Px(visibility.base_thickness_px);
    }
    let thumb = commands
        .spawn((
            thumb_node,
            ScrollViewScrollbarThumb,
            BackgroundColor(painted_thumb_color.with_alpha(thumb_alpha)),
            ScrollbarDragState::default(),
            ScrollPanTracker::default(),
            ScrollbarThumbDrag::default(),
            ChildOf(track),
        ))
        .id();

    register_track_tap_observer(commands, track, thumb, parent, axis);
    register_scrollbar_thumb_drag_observers(commands, thumb, track, parent, axis);
}

/// Track-tap paging (WP-9/S-21): a press on the track outside the thumb
/// pages by `80 %` of the viewport main extent over `100 ms` with
/// `EaseInOut` (Flutter's `moveTo` increment,
/// `widgets/scrollbar.dart:1922-1959`), through the owner's
/// [`ScrollViewState::animate_to`] — so clamping physics aborts at the
/// edge instead of running the full duration on it (WP-6). Presses on
/// the thumb itself belong to the thumb-drag observers.
fn register_track_tap_observer(
    commands: &mut Commands,
    track: Entity,
    thumb: Entity,
    root: Entity,
    axis: ScrollAxis,
) {
    commands.entity(track).observe(
        move |mut press: On<PointerPress>,
              mut states: Query<&mut ScrollViewState>,
              visibilities: Query<&ScrollbarVisibility>,
              nodes: Query<(
            &ComputedNode,
            &UiGlobalTransform,
            Option<&ComputedUiRenderTargetInfo>,
        )>,
              ui_scale: Option<Res<UiScale>>| {
            if press.entity == thumb {
                return;
            }
            press.propagate(false);
            let Ok((node, transform, target_info)) = nodes.get(track) else {
                return;
            };
            let scale_factor = target_info.map_or(1.0, ComputedUiRenderTargetInfo::scale_factor);
            let ui_scale = ui_scale.as_deref().map_or(1.0, |scale| scale.0);
            if !ui_scale.is_finite() || ui_scale == 0.0 {
                return;
            }
            let Some(normalized) = node.normalize_point(
                *transform,
                press.pointer.position * (scale_factor / ui_scale),
            ) else {
                return;
            };
            let Ok(mut state) = states.get_mut(root) else {
                return;
            };
            let click_fraction = main_component(axis, normalized) + 0.5;
            // The painted thumb (WP-8/SCROLL-15): its centre in
            // traversable-track space, converted back into
            // track-node space (margin inset included) so the
            // tap comparison runs against what is actually
            // painted. Bars without a visibility component keep
            // the legacy fraction.
            let viewport_main = main_component(axis, state.viewport_extent);
            let (fraction, normalized_offset) = visibilities.get(track).map_or_else(
                |_| state.thumb_fraction_and_offset_for(axis),
                |visibility| visibility.painted_thumb_fraction_and_offset(&state),
            );
            let mut thumb_center = fraction.mul_add(0.5, normalized_offset * (1.0 - fraction));
            if let Ok(visibility) = visibilities.get(track) {
                let track_length = visibility.track_length_px(viewport_main);
                let traversable = visibility.traversable_track_length_px(viewport_main);
                if track_length > 0.0 && track_length.is_finite() {
                    thumb_center = thumb_center
                        .mul_add(traversable, visibility.resolved_main_axis_margin_px())
                        / track_length;
                }
            }
            // Paint-mirrored views (SCROLL-04/WP-3): the painted
            // thumb sits at the mirrored track position, so compare
            // the physical click against the mirrored centre and
            // page in pixels space (a tap physically above a
            // mirrored thumb pages *forward*).
            let mirrored = state.paint_mirrored() && axis == state.axis;
            let thumb_center = if mirrored {
                1.0 - thumb_center
            } else {
                thumb_center
            };
            let physical_direction = track_tap_direction(click_fraction, thumb_center);
            let direction = if mirrored {
                -physical_direction
            } else {
                physical_direction
            };
            if direction == 0.0 {
                return;
            }
            if !viewport_main.is_finite() || viewport_main <= 0.0 {
                return;
            }
            let target =
                state.offset + main_vector(axis, Vec2::splat(direction * 0.8 * viewport_main));
            state.animate_to(target, 0.1, EasingCurve::EaseInOut);
        },
    );
}

/// Thumb-drag observers (WP-9/S-21).
///
/// Drags move the owner through `apply_user_offset` (so bouncing
/// rubber-bands past the edges and clamping rejects the excess, like
/// a content drag), pointer samples accumulate in the thumb's
/// [`ScrollPanTracker`], and the release seeds the owner velocity
/// through the same per-axis fling gates as a trackpad pan (never
/// under reduced motion).
///
/// Public since WP-23-9/CUP-05 so design-system bars that paint their
/// own thumb (Cupertino's animated thickness/radius and dynamic
/// color) reuse the exact foundation drag physics — Flutter's
/// `position.drag` routing (`widgets/scrollbar.dart:1811`), the
/// desktop clamp (`:1755-1768`) and the mobile-only release fling
/// (`:1895-1898`) — instead of Bevy's native clamped thumb drag. The
/// thumb must carry [`ScrollbarThumbDrag`], [`ScrollPanTracker`] and
/// `ScrollbarDragState`; the track should carry a
/// [`ScrollbarVisibility`] component (without the
/// [`ScrollViewScrollbarTrack`] marker, so the foundation sync pass
/// does not also paint the bar) whose minima/margins describe the
/// painted thumb the drag ratio is derived from.
#[allow(
    clippy::too_many_lines,
    reason = "the cohesive thumb drag start/move/release/cancel observer set for one thumb"
)]
pub fn register_scrollbar_thumb_drag_observers(
    commands: &mut Commands,
    thumb: Entity,
    track: Entity,
    root: Entity,
    axis: ScrollAxis,
) {
    commands.entity(thumb).observe(
        move |mut start: On<PointerDragStart>,
              time: Option<Res<Time>>,
              mut states: Query<&mut ScrollViewState>,
              mut drags: Query<&mut ScrollbarThumbDrag>,
              mut pans: Query<&mut ScrollPanTracker>,
              mut drag_states: Query<&mut ScrollbarDragState>| {
            start.propagate(false);
            let Ok(state) = states.get_mut(root) else {
                return;
            };
            let Ok(mut drag) = drags.get_mut(thumb) else {
                return;
            };
            // Only the origin is frozen (WP-8/S-04): the
            // pointer→offset ratio is re-derived from the current
            // state on every drag event, so content growth or a
            // min-thumb-clamped painted length mid-drag is honoured
            // the way Flutter's `getTrackToScroll` honours it.
            drag.origin_offset = state.offset;
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            if let Ok(mut pan) = pans.get_mut(thumb) {
                pan.active = true;
                pan.samples.clear();
                pan.samples.push((now, Vec2::ZERO));
            }
            if let Ok(mut drag_state) = drag_states.get_mut(thumb) {
                drag_state.dragging = true;
            }
        },
    );

    commands.entity(thumb).observe(
        move |mut drag_event: On<PointerDrag>,
              time: Option<Res<Time>>,
              mut states: Query<&mut ScrollViewState>,
              drags: Query<&ScrollbarThumbDrag>,
              mut pans: Query<&mut ScrollPanTracker>,
              visibilities: Query<&ScrollbarVisibility>,
              configs: Query<&ScrollConfig>| {
            drag_event.propagate(false);
            let Ok(drag) = drags.get(thumb) else {
                return;
            };
            let Ok(mut state) = states.get_mut(root) else {
                return;
            };
            // WP-8/S-04 (`getTrackToScroll`,
            // `widgets/scrollbar.dart:674-679`): the ratio is
            // `scrollableExtent / (traversableTrack - paintedThumb)`
            // over the *current* metrics and the *painted* (min-
            // clamped) thumb length this drag would paint right
            // now — the same source `sync::thumb_state` paints
            // from — never the frozen content/track ratio.
            let viewport_main = main_component(axis, state.viewport_extent);
            let max_main = main_component(axis, state.finite_max_offset());
            let (traversable, fraction) = visibilities.get(track).map_or_else(
                |_| (viewport_main, state.thumb_fraction_and_offset_for(axis).0),
                |visibility| {
                    (
                        visibility.traversable_track_length_px(viewport_main),
                        visibility.painted_thumb_fraction_and_offset(&state).0,
                    )
                },
            );
            let movable = fraction.mul_add(-traversable, traversable);
            if !movable.is_finite() || movable <= 0.0 || !max_main.is_finite() {
                return;
            }
            let ratio = max_main / movable;
            if !ratio.is_finite() || ratio <= 0.0 {
                return;
            }
            let distance_main = main_component(axis, drag_event.event().distance);
            // Paint-mirrored thumbs drag inverted (SCROLL-04/WP-3):
            // dragging the thumb up moves the mirrored thumb up,
            // which *increases* the pixels offset toward the
            // physical top. The pan samples below derive from
            // `target_main`, so the release velocity follows.
            let drag_sign = if state.paint_mirrored() && axis == state.axis {
                -1.0
            } else {
                1.0
            };
            let mut target_main = (drag_sign * distance_main)
                .mul_add(ratio, main_component(axis, drag.origin_offset));
            // WP-8/SCROLL-14 (S-06): on desktop platforms the drag
            // target is clamped into the legal range before
            // `apply_user_offset` (Flutter
            // `widgets/scrollbar.dart:1755-1768`) — a desktop thumb
            // never rubber-bands past an edge. iOS/Android (and
            // platform-less legacy configs) keep the rubber-band
            // path when the physics allow it.
            let desktop = configs
                .get(root)
                .is_ok_and(|config| config.platform.is_some_and(ScrollPlatform::is_desktop));
            if desktop && max_main.is_finite() {
                target_main = target_main.clamp(0.0, max_main.max(0.0));
            }
            let delta_main = target_main - main_component(axis, state.offset);
            let desired = main_vector(axis, Vec2::splat(delta_main));
            let _ = state.apply_user_offset(desired);
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            if let Ok(mut pan) = pans.get_mut(thumb) {
                let travelled = main_vector(
                    axis,
                    Vec2::splat(target_main - main_component(axis, drag.origin_offset)),
                );
                pan.samples.push((now, travelled));
                while pan.samples.len() > DRAG_VELOCITY_HISTORY_SIZE {
                    pan.samples.remove(0);
                }
            }
        },
    );

    commands.entity(thumb).observe(
        move |mut end: On<PointerDragEnd>,
              time: Option<Res<Time>>,
              motion: Option<Res<UiMotionConfig>>,
              mut states: Query<&mut ScrollViewState>,
              mut pans: Query<&mut ScrollPanTracker>,
              mut drags: Query<&mut ScrollbarThumbDrag>,
              mut drag_states: Query<&mut ScrollbarDragState>,
              configs: Query<&ScrollConfig>| {
            end.propagate(false);
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            let reduced_motion = motion.is_some_and(|motion| motion.reduced_motion);
            finish_thumb_drag(
                thumb,
                root,
                &mut states,
                &mut pans,
                &mut drags,
                &mut drag_states,
                &configs,
                now,
                reduced_motion,
                true,
            );
        },
    );

    commands.entity(thumb).observe(
        move |_cancel: On<PointerCancel>,
              time: Option<Res<Time>>,
              mut states: Query<&mut ScrollViewState>,
              mut pans: Query<&mut ScrollPanTracker>,
              mut drags: Query<&mut ScrollbarThumbDrag>,
              mut drag_states: Query<&mut ScrollbarDragState>,
              configs: Query<&ScrollConfig>| {
            let now = time.as_deref().map_or_default(Time::elapsed_secs);
            finish_thumb_drag(
                thumb,
                root,
                &mut states,
                &mut pans,
                &mut drags,
                &mut drag_states,
                &configs,
                now,
                false,
                false,
            );
        },
    );
}

/// Ends a thumb drag: clears the tracking state and, on a normal
/// release (`seed_fling`), seeds the owner's velocity from the tracked
/// offset samples through the pan fling gates.
#[allow(
    clippy::too_many_arguments,
    reason = "the thumb drag observer query set, forwarded whole"
)]
fn finish_thumb_drag(
    thumb: Entity,
    root: Entity,
    states: &mut Query<&mut ScrollViewState>,
    pans: &mut Query<&mut ScrollPanTracker>,
    drags: &mut Query<&mut ScrollbarThumbDrag>,
    drag_states: &mut Query<&mut ScrollbarDragState>,
    configs: &Query<&ScrollConfig>,
    now: f32,
    reduced_motion: bool,
    seed_fling: bool,
) {
    if let Ok(mut pan) = pans.get_mut(thumb) {
        if seed_fling
            && !reduced_motion
            && let Ok(mut state) = states.get_mut(root)
        {
            // WP-8/SCROLL-14: desktop platforms release with
            // velocity zero (Flutter
            // `widgets/scrollbar.dart:1895-1898` — only
            // iOS/Android fling a thumb release). Platform-less
            // configs keep the legacy seeding.
            let desktop = configs
                .get(root)
                .is_ok_and(|config| config.platform.is_some_and(ScrollPlatform::is_desktop));
            if desktop {
                state.scroll_velocity = Vec2::ZERO;
            } else {
                let estimate = estimate_velocity(&pan.samples, now);
                let candidate = state.axis.mask(estimate.velocity);
                let min_fling = state.physics.min_fling_velocity();
                let max_fling = state.physics.max_fling_velocity(state.deceleration_rate);
                // A policy `minFlingDistance` override outranks the touch
                // slop fallback here too (SCROLL-01).
                let min_distance = state.effective_min_fling_distance(DRAG_SLOP_PX);
                state.scroll_velocity = Vec2::new(
                    fling_axis_velocity(
                        candidate.x,
                        0.0,
                        estimate.offset.x,
                        min_distance,
                        min_fling,
                        max_fling,
                        now,
                        f32::NEG_INFINITY,
                    ),
                    fling_axis_velocity(
                        candidate.y,
                        0.0,
                        estimate.offset.y,
                        min_distance,
                        min_fling,
                        max_fling,
                        now,
                        f32::NEG_INFINITY,
                    ),
                );
            }
            state.reset_rubber_band_decision();
        }
        pan.active = false;
        pan.samples.clear();
    }
    if let Ok(mut drag_state) = drag_states.get_mut(thumb) {
        drag_state.dragging = false;
    }
    if let Ok(mut drag) = drags.get_mut(thumb) {
        *drag = ScrollbarThumbDrag::default();
    }
}

#[cfg(test)]
mod tests {
    use super::track_tap_direction;

    #[test]
    fn track_tap_direction_pages_towards_click_side() {
        // Click past (below/right of) the thumb centre pages forward,
        // before it pages back, exactly on it does nothing.
        assert_eq!(track_tap_direction(0.9, 0.25), 1.0);
        assert_eq!(track_tap_direction(0.1, 0.75), -1.0);
        assert_eq!(track_tap_direction(0.5, 0.5), 0.0);
    }
}

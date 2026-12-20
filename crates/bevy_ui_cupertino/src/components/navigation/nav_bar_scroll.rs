use super::nav_bar::CupertinoNavBarHairline;
use super::shared::{
    CupertinoNavBarBottomMode, NAV_BAR_HEIGHT_DP, NAV_BAR_LARGE_TITLE_HEIGHT_DP,
    NAV_BAR_SEARCH_CANCEL_WIDTH_DP, NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP,
    NAV_BAR_TITLE_FADE_DURATION_MS,
};
use crate::components::shared::reduced_motion;
use bevy::color::{Color, Mix};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::Children;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, ComputedNode, Display, Node, Val};
use bevy_ui_foundation::{EasingCurve, ScrollViewState, TimedCurve, UiMotionConfig, UiOpacity};

/// Scroll distance over which the navigation bar background/border
/// fade in, in logical pixels (`_kNavBarScrollUnderAnimationExtent`,
/// 10 dp, `cupertino/nav_bar.dart:60`).
pub const NAV_BAR_SCROLL_UNDER_EXTENT_DP: f32 = 10.0;

// ── Scroll coupling ─────────────────────────────────────────────────────────

/// Scroll coupling of a navigation bar root.
///
/// The linked scroll view's offset drives, through
/// `sync_cupertino_nav_bar_scroll_system`: the background/border lerp
/// between the `*_start` colours (the parent scaffold colour / a
/// transparent border while `automaticBackgroundVisibility` applies)
/// and the `*_full` colours (Flutter's `Color.lerp` /
/// `Border.lerp` at `cupertino/nav_bar.dart:745-757,1504-1516`), the
/// large-title collapse over `maxExtent - minExtent`, the middle-title
/// transfer fade after the threshold, the bottom slot's shrink, and —
/// on searchable bars — the search morph driven by
/// [`CupertinoNavBarSearchState`].
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "link flags mirror Flutter's independent nav-bar visibility switches"
)]
pub struct CupertinoNavBarScrollLink {
    /// Linked scroll view whose `ScrollViewState.offset.y` drives the bar.
    pub scroll: Entity,
    /// Bar background before any content scrolls under (`t = 0`).
    pub background_start: Color,
    /// Bar background at full scroll-under coverage (`t = 1`).
    pub background_full: Color,
    /// Hairline colour before any content scrolls under.
    pub border_start: Color,
    /// Hairline colour at full coverage.
    pub border_full: Color,
    /// Large-title section entity collapsed by scrolling, if any.
    pub large_title_section: Option<Entity>,
    /// Middle overlay entity faded in on collapse (title transfer).
    pub middle_overlay: Option<Entity>,
    /// Whether the middle overlay is a user-supplied title (vs the
    /// transferred large title): user titles stay visible when
    /// `always_show_middle` holds (Flutter's `alwaysShowMiddle`,
    /// `cupertino/nav_bar.dart:1497`).
    pub middle_is_user: bool,
    /// Whether a user middle title stays visible while the large title
    /// is shown (Flutter's `alwaysShowMiddle`, default `true`).
    pub always_show_middle: bool,
    /// Middle-transfer fade (`0.0` hidden .. `1.0` shown), retargeted
    /// over [`NAV_BAR_TITLE_FADE_DURATION_MS`] when the threshold
    /// flips (Flutter's 150 ms `AnimatedOpacity`,
    /// `cupertino/nav_bar.dart:1825-1829`).
    pub middle_fade: TimedCurve,
    /// Last threshold verdict the fade was retargeted for.
    pub middle_visible: bool,
    /// 44 dp toolbar row entity shrunk by the search morph, if any.
    pub row: Option<Entity>,
    /// Leading slot entity faded by the search morph, if any.
    pub leading_slot: Option<Entity>,
    /// Trailing slot entity faded by the search morph, if any.
    pub trailing_slot: Option<Entity>,
    /// Bottom slot entity shrunk in `Automatic` mode, if any.
    pub bottom: Option<Entity>,
    /// Whether the bottom slot shrinks while scrolling.
    pub bottom_mode: CupertinoNavBarBottomMode,
    /// Declared bottom slot height in dp (`0.0` = measure once from the
    /// laid-out bottom node).
    pub bottom_height_dp: f32,
    /// Bottom height captured from the first layout pass.
    pub bottom_measured_dp: f32,
    /// Search Cancel button entity driving the search morph, if any.
    pub search_cancel: Option<Entity>,
    /// Whether the (inactive) backdrop filter blur is enabled
    /// (Flutter's `enableBackgroundFilterBlur`); stored for the WP-17
    /// backdrop pass, not rendered yet (see
    /// `CupertinoNavBarBackdropBlur`).
    pub enable_background_filter_blur: bool,
}

impl CupertinoNavBarScrollLink {
    /// Creates a link with the bar at its `t = 0` colours and no
    /// large-title/middle/bottom/search coupling yet.
    #[must_use]
    pub fn new(
        scroll: Entity,
        background_start: Color,
        background_full: Color,
        border_start: Color,
        border_full: Color,
    ) -> Self {
        Self {
            scroll,
            background_start,
            background_full,
            border_start,
            border_full,
            large_title_section: None,
            middle_overlay: None,
            middle_is_user: false,
            always_show_middle: true,
            middle_fade: TimedCurve::settled_at(0.0),
            middle_visible: false,
            row: None,
            leading_slot: None,
            trailing_slot: None,
            bottom: None,
            bottom_mode: CupertinoNavBarBottomMode::Automatic,
            bottom_height_dp: 0.0,
            bottom_measured_dp: 0.0,
            search_cancel: None,
            enable_background_filter_blur: true,
        }
    }
}

// ── Searchable state ────────────────────────────────────────────────────────

/// Toggle state of a searchable sliver navigation bar.
///
/// Attached to the bar root the
/// [`CupertinoSliverNavigationBar::search`](super::CupertinoSliverNavigationBar::search)
/// constructor spawned (Flutter's search animation controller,
/// `cupertino/nav_bar.dart:1273-1279,1333-1338`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoNavBarSearchState {
    /// Whether the search UI is active (field expanded, Cancel shown).
    pub active: bool,
    /// Morph progress `0.0` (inactive) .. `1.0` (active) over
    /// [`super::NAV_BAR_SEARCH_DURATION_MS`] with `easeInOut`.
    pub progress_curve: TimedCurve,
}

impl Default for CupertinoNavBarSearchState {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoNavBarSearchState {
    /// Creates the inactive state settled at progress `0.0`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: false,
            progress_curve: TimedCurve::settled_at(0.0),
        }
    }

    /// Current morph progress in `0.0..=1.0`.
    #[must_use]
    pub fn progress(&self) -> f32 {
        self.progress_curve.value().clamp(0.0, 1.0)
    }

    /// Toggles the active state, retargeting the morph proportionally
    /// over the search duration.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        let target = if active { 1.0 } else { 0.0 };
        let current = self.progress();
        let full = crate::u32_to_f32(super::NAV_BAR_SEARCH_DURATION_MS) / 1000.0;
        self.progress_curve = TimedCurve::new(
            current,
            target,
            full * (target - current).abs(),
            EasingCurve::EaseInOut,
        );
    }
}

/// Advances every searchable bar's morph curve (reduced motion snaps).
/// Registered by `CupertinoNavigationPlugin`.
pub fn step_cupertino_nav_bar_search_system(
    time: Option<Res<Time>>,
    theme: Option<Res<crate::foundations::theme::CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut states: Query<&mut CupertinoNavBarSearchState>,
) {
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let rm = reduced_motion(theme.as_deref(), motion.as_deref());
    for mut state in &mut states {
        let _ = state.progress_curve.step(dt, rm);
    }
}

/// Sanitised scroll offset: non-finite or negative reads as `0.0`
/// (overscroll above the top never un-fades the bar).
fn scroll_offset(offset: f32) -> f32 {
    if offset.is_finite() && offset > 0.0 {
        offset
    } else {
        0.0
    }
}

/// Drives scroll-linked navigation bars from their scroll offset.
///
/// Sliver-style bars follow Flutter's delegate math
/// (`cupertino/nav_bar.dart:1468-1516`): with
/// `maxExtent = 44 + largeTitle + bottom` and
/// `minExtent = 44 + (always ? bottom : 0)`, the large title transfers
/// at `maxExtent - minExtent - 10` and the background/border lerp runs
/// over the 10 dp after that threshold. Static bars lerp over the
/// first 10 dp of scroll (`cupertino/nav_bar.dart:691-729`). The
/// middle transfer fades over 150 ms from the threshold flip, the
/// `Automatic` bottom shrinks over its own height, and the search
/// morph (when present) scales the row, large title, slots, and
/// Cancel width by its progress. Bars without a
/// [`CupertinoNavBarScrollLink`] are untouched. Registered by
/// `CupertinoNavigationPlugin` after the theme colour sync.
#[allow(
    clippy::too_many_arguments,
    reason = "one cohesive paint pass over the bar subtree kinds"
)]
#[allow(
    clippy::too_many_lines,
    reason = "cohesive scroll paint: lerp, collapse, transfer fade, bottom shrink, search morph"
)]
pub fn sync_cupertino_nav_bar_scroll_system(
    time: Option<Res<Time>>,
    theme: Option<Res<crate::foundations::theme::CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    scrolls: Query<&ScrollViewState>,
    search_states: Query<&CupertinoNavBarSearchState>,
    mut bars: Query<
        (
            Entity,
            &mut CupertinoNavBarScrollLink,
            &mut BackgroundColor,
            Option<&Children>,
        ),
        Without<CupertinoNavBarHairline>,
    >,
    mut hairlines: Query<&mut BackgroundColor, With<CupertinoNavBarHairline>>,
    computed: Query<&ComputedNode>,
    mut nodes: Query<&mut Node>,
    mut opacities: Query<&mut UiOpacity>,
) {
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let rm = reduced_motion(theme.as_deref(), motion.as_deref());
    for (bar, mut link, mut background, children) in &mut bars {
        let offset = scrolls
            .get(link.scroll)
            .map_or(0.0, |scroll| scroll_offset(scroll.offset.y));
        let search_progress = search_states
            .get(bar)
            .map_or(0.0, CupertinoNavBarSearchState::progress);
        let search_active = search_states.get(bar).is_ok_and(|state| state.active);

        // Bottom slot measurement (once) and shrink factor.
        let mut bottom_full = link.bottom_height_dp;
        if bottom_full <= 0.0 {
            bottom_full = link.bottom_measured_dp;
        }
        if bottom_full <= 0.0
            && let Some(bottom) = link.bottom
            && let Ok(node) = nodes.get(bottom)
        {
            let measured = match node.height {
                Val::Px(height) if height > 0.0 => height,
                _ => computed.get(bottom).map_or(0.0, |computed| {
                    let inverse = computed.inverse_scale_factor;
                    let inverse = if inverse.is_finite() && inverse > 0.0 {
                        inverse
                    } else {
                        1.0
                    };
                    let height = computed.size().y * inverse;
                    if height.is_finite() && height > 0.0 {
                        height
                    } else {
                        0.0
                    }
                }),
            };
            if measured > 0.0 {
                link.bottom_measured_dp = measured;
                bottom_full = measured;
            }
        }
        let bottom_always = link.bottom_mode.is_always() || search_active;
        let bottom_shrink = if bottom_always || bottom_full <= 0.0 {
            0.0
        } else {
            (offset / bottom_full).clamp(0.0, 1.0)
        };
        let bottom_visible = bottom_full * (1.0 - bottom_shrink);

        let large_full = if link.large_title_section.is_some() {
            NAV_BAR_LARGE_TITLE_HEIGHT_DP
        } else {
            0.0
        };
        let max_extent = NAV_BAR_HEIGHT_DP + large_full + bottom_full;
        let min_extent = NAV_BAR_HEIGHT_DP + if bottom_always { bottom_full } else { 0.0 };
        let threshold = (max_extent - min_extent - NAV_BAR_SHOW_LARGE_TITLE_THRESHOLD_DP).max(0.0);

        // Background/border endpoint lerp.
        let t = if link.large_title_section.is_some() {
            ((offset - threshold - NAV_BAR_SCROLL_UNDER_EXTENT_DP) / NAV_BAR_SCROLL_UNDER_EXTENT_DP)
                .clamp(0.0, 1.0)
        } else {
            (offset / NAV_BAR_SCROLL_UNDER_EXTENT_DP).clamp(0.0, 1.0)
        };
        let expected_bg = link.background_start.mix(&link.background_full, t);
        if background.0 != expected_bg {
            background.0 = expected_bg;
        }
        if let Some(children) = children {
            let expected_border = link.border_start.mix(&link.border_full, t);
            for child in children {
                if let Ok(mut hairline_bg) = hairlines.get_mut(*child)
                    && hairline_bg.0 != expected_border
                {
                    hairline_bg.0 = expected_border;
                }
            }
        }

        // Large-title collapse over the header extent, scaled by the
        // search morph.
        if let Some(section) = link.large_title_section
            && let Ok(mut node) = nodes.get_mut(section)
        {
            let visible = (max_extent - offset - NAV_BAR_HEIGHT_DP - bottom_visible)
                .clamp(0.0, large_full)
                * (1.0 - search_progress);
            let height = Val::Px(visible);
            if node.height != height {
                node.height = height;
            }
            let display = if visible <= 0.0 {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
            let expected_opacity = if offset < threshold { 1.0 } else { 0.0 };
            if let Ok(mut opacity) = opacities.get_mut(section)
                && (opacity.0 - expected_opacity).abs() > f32::EPSILON
            {
                opacity.0 = expected_opacity;
            }
        }

        // Middle transfer fade (150 ms from the threshold flip).
        let _ = link.middle_fade.step(dt, rm);
        if let Some(middle) = link.middle_overlay {
            let target_visible = if link.middle_is_user && link.always_show_middle {
                true
            } else {
                offset >= threshold
            };
            if target_visible != link.middle_visible {
                link.middle_visible = target_visible;
                let target = if target_visible { 1.0 } else { 0.0 };
                let current = link.middle_fade.value();
                let full = crate::u32_to_f32(NAV_BAR_TITLE_FADE_DURATION_MS) / 1000.0;
                link.middle_fade = TimedCurve::new(
                    current,
                    target,
                    full * (target - current).abs(),
                    EasingCurve::Linear,
                );
            }
            if let Ok(mut opacity) = opacities.get_mut(middle) {
                let expected = link.middle_fade.value().clamp(0.0, 1.0);
                if (opacity.0 - expected).abs() > f32::EPSILON {
                    opacity.0 = expected;
                }
            }
        }

        // Search morph: toolbar row, slots, and Cancel width/opacity.
        if let Some(row) = link.row
            && let Ok(mut node) = nodes.get_mut(row)
        {
            let height = Val::Px(NAV_BAR_HEIGHT_DP * (1.0 - search_progress));
            if node.height != height {
                node.height = height;
            }
        }
        for slot in [link.leading_slot, link.trailing_slot]
            .into_iter()
            .flatten()
        {
            if let Ok(mut opacity) = opacities.get_mut(slot) {
                let expected = 1.0 - search_progress;
                if (opacity.0 - expected).abs() > f32::EPSILON {
                    opacity.0 = expected;
                }
            }
        }
        if let Some(cancel) = link.search_cancel {
            if let Ok(mut node) = nodes.get_mut(cancel) {
                let width = Val::Px(NAV_BAR_SEARCH_CANCEL_WIDTH_DP * search_progress);
                if node.width != width {
                    node.width = width;
                }
            }
            if let Ok(mut opacity) = opacities.get_mut(cancel)
                && (opacity.0 - search_progress).abs() > f32::EPSILON
            {
                opacity.0 = search_progress;
            }
        }

        // Automatic bottom shrink.
        if let Some(bottom) = link.bottom
            && bottom_full > 0.0
            && let Ok(mut node) = nodes.get_mut(bottom)
        {
            let height = Val::Px(bottom_visible);
            if node.height != height {
                node.height = height;
            }
            let display = if bottom_visible <= 0.0 {
                Display::None
            } else {
                Display::Flex
            };
            if node.display != display {
                node.display = display;
            }
        }
    }
}

/// Toggles a searchable bar's state from its spawn observers and
/// emits [`CupertinoNavBarSearchToggled`](super::CupertinoNavBarSearchToggled)
/// on a real flip.
pub(super) fn toggle_search(
    commands: &mut Commands,
    bar: Entity,
    state: &mut CupertinoNavBarSearchState,
    active: bool,
) {
    if state.active != active {
        state.set_active(active);
        commands.trigger(super::CupertinoNavBarSearchToggled {
            entity: bar,
            active,
        });
    }
}

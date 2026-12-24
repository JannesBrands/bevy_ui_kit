//! The `ScrollView` container builder.

use super::behavior::ScrollBehaviorSpawnFlags;
use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::config::ScrollViewKeyboardDismissBehavior;
use super::control::ControllerId;
use super::control::ScrollControllerMembership;
use super::fixed_extent::FixedExtentSnap;
use super::keyboard::KeyboardIncrementCalculator;
use super::keyboard::ScrollIncrementDetails;
use super::observers::register_scroll_drag_observers;
use super::overscroll_indicator::OverscrollIndicator;
use super::overscroll_indicator::OverscrollIndicatorMode;
use super::overscroll_indicator::spawn_overscroll_indicator;
use super::page_snap::PageSnap;
use super::physics::ScrollAxis;
use super::physics::ScrollClipBehavior;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::policy::ScrollPhysicsPolicy;
use super::scrollbar::ScrollbarSide;
use super::scrollbar_spawn::ScrollbarSpec;
use super::scrollbar_spawn::spawn_scrollbar;
use super::state::ScrollExtentsMeasured;
use super::state::ScrollViewState;
use crate::core::AnyUiElement;
use crate::core::IntoUiElement;
use crate::core::ParentElement;
use crate::core::Styled;
use crate::core::UiStyle;
use crate::layout::SafeAreaNode;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::ui::FlexDirection;
use bevy::ui::PositionType;
use bevy::ui::RelativeCursorPosition;
use bevy::ui::ScrollPosition;
use bevy::ui::Val;

/// Makes a scroll root a press target in its own right.
///
/// Applies unless the author opted out via `pickable_ignore`: presses that
/// land on viewport gaps or padding hit no content child, and apps running
/// with `UiPickingSettings.require_markers` only hover marked nodes.
///
/// [`Pickable`] with both flags matches the no-component default (hoverable,
/// blocks lower entities) in marker-free apps while keeping gap presses on
/// the root in marker-gated ones.
pub(super) fn insert_root_pickable(commands: &mut Commands, root: Entity, pickable_ignore: bool) {
    if !pickable_ignore {
        commands.entity(root).insert(Pickable {
            should_block_lower: true,
            is_hoverable: true,
        });
    }
}

/// Resolves the [`ScrollConfig`] a spawn site materializes.
///
/// The builder's explicit `physics`/`deceleration_rate`/`always_scrollable`
/// calls win over the config's corresponding fields (WP-4).
///
/// A physics policy's `base` folds into `config.physics` next
/// (SCROLL-01/WP-1): it outranks the config's plain physics field but loses
/// to the builder's explicit call, so `config.physics` is the final base
/// every spawn site materializes. The policy's other overrides flatten in
/// `ScrollConfig::effective_physics`.
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "spawn-time builder fields threaded into one resolution helper"
)]
pub(super) fn resolve_spawn_config(
    config: Option<ScrollConfig>,
    physics: ScrollPhysics,
    physics_set: bool,
    deceleration_rate: ScrollDecelerationRate,
    deceleration_set: bool,
    always_scrollable: bool,
    always_scrollable_set: bool,
) -> ScrollConfig {
    let mut config = config.unwrap_or_default();
    if physics_set {
        config.physics = physics;
    }
    if deceleration_set {
        config.deceleration_rate = deceleration_rate;
    }
    if always_scrollable_set {
        config.always_scrollable = always_scrollable;
    }
    if !physics_set && let Some(policy) = &config.physics_policy {
        config.physics = policy.base;
    }
    config
}

/// Stamps the builder's direction calls onto the resolved config.
///
/// `reverse()` wins over the config's flag, and `axis_direction()` stamps the
/// explicit direction (which then outranks the axis-plus-reverse derivation,
/// SCROLL-04/WP-3).
///
/// Shared with `CustomScrollView` since WP-26-8/SCROLL-31 so the main sync's
/// config materialization cannot clobber a reversed sliver viewport's
/// direction back to the config default.
pub(super) const fn inject_builder_direction(
    config: &mut ScrollConfig,
    reverse: Option<bool>,
    axis_direction: Option<AxisDirection>,
) {
    if let Some(reverse) = reverse {
        config.reverse = reverse;
    }
    if let Some(direction) = axis_direction {
        config.axis_direction = Some(direction);
    }
}

/// Materializes the page-snap implicit-scrolling default (S-07/WP-4)
/// onto a freshly built state (extracted from `spawn_into`).
fn apply_page_snap_implicit_default(
    state: &mut ScrollViewState,
    page_snap_present: bool,
    policy: Option<&ScrollPhysicsPolicy>,
) {
    if page_snap_present && !policy_sets_allow_implicit_scrolling(policy) {
        state.allow_implicit_scrolling = false;
    }
}

/// Finalizes a freshly built spawn state (extracted from `spawn_into`).
///
/// Applies the page-snap implicit default plus the flex-content bookkeeping
/// (SCROLL-04/WP-3): the sync pass may flip the wrapper and mirror the
/// painted `ScrollPosition` for this root, and the host-styled base direction
/// is remembered so a live direction toggle can restore it.
///
/// Returns the initial offset and the content wrapper's flex direction.
fn finalize_spawn_state(
    state: &mut ScrollViewState,
    page_snap_present: bool,
    config: &ScrollConfig,
    style_flex: FlexDirection,
    axis: ScrollAxis,
) -> (Vec2, FlexDirection) {
    // Page-snap views do not scroll implicitly by default
    // (`PageScrollPhysics.allowImplicitScrolling == false`,
    // `widgets/page_view.dart:639`; S-07/WP-4).
    apply_page_snap_implicit_default(state, page_snap_present, config.physics_policy.as_ref());
    state.flex_content = true;
    state.content_wrapper_base_flex = style_flex;
    let initial_offset = state.offset;
    let wrapper_flex = content_wrapper_flex(axis, state.axis_direction, style_flex);
    (initial_offset, wrapper_flex)
}

/// Inserts the primary-view and controller-membership markers
/// (extracted from `spawn_into`; SCROLL-08/WP-4) plus the optional
/// keyboard-increment calculator component (WP-5/SCROLL-09).
fn apply_spawn_markers(
    commands: &mut Commands,
    root: Entity,
    primary: bool,
    controller: Option<ControllerId>,
    keyboard_increment_calculator: Option<KeyboardIncrementCalculator>,
) {
    if primary {
        commands
            .entity(root)
            .insert(super::control::PrimaryScrollView);
    }
    // The marker is reconciled into `ScrollControllerRegistry` by
    // `sync_scroll_controller_registry_system` (spawn only has
    // `Commands`, no resource access).
    if let Some(id) = controller {
        commands
            .entity(root)
            .insert(ScrollControllerMembership { id });
    }
    if let Some(calculator) = keyboard_increment_calculator {
        commands.entity(root).insert(calculator);
    }
}

/// Whether `policy` (or any parent in its chain) explicitly sets
/// `allow_implicit_scrolling` (S-07/WP-4).
///
/// An explicit value wins over the page-snap spawn default, mirroring
/// Flutter's `_ForceImplicitScrollPhysics` parent wrapping `PageScrollPhysics`
/// (`widgets/page_view.dart:547-578,1014`).
///
/// Shared with the sync pass, whose config-change materialization would
/// otherwise re-derive the flag from the base physics and undo the spawn
/// default on the very first frame.
pub(super) fn policy_sets_allow_implicit_scrolling(policy: Option<&ScrollPhysicsPolicy>) -> bool {
    let mut current = policy;
    while let Some(policy) = current {
        if policy.allow_implicit_scrolling.is_some() {
            return true;
        }
        current = policy.parent.as_deref();
    }
    false
}

/// Folds the builder's [`ScrollPhysicsPolicy`] into the resolved config.
///
/// Its `base` becomes `config.physics` unless the host set physics
/// explicitly, and the policy replaces any policy the config already
/// carried.
fn inject_builder_policy(
    config: &mut ScrollConfig,
    policy: Option<ScrollPhysicsPolicy>,
    physics_set: bool,
) {
    if let Some(policy) = policy {
        if !physics_set {
            config.physics = policy.base;
        }
        config.physics_policy = Some(policy);
    }
}

/// Resolves the builder's spawn config plus its WP-2 inheritance
/// markers and stamps shrink-wrap/clip onto `style` (extracted from
/// `spawn_into`).
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time builder fields threaded into one resolution helper"
)]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "spawn-time builder explicit-set flags threaded into one resolution helper"
)]
fn resolve_builder_spawn(
    config: Option<ScrollConfig>,
    physics: ScrollPhysics,
    physics_set: bool,
    deceleration_rate: ScrollDecelerationRate,
    deceleration_set: bool,
    scrollbar_always_scrollable: bool,
    always_scrollable_set: bool,
    physics_policy: Option<ScrollPhysicsPolicy>,
    reverse: Option<bool>,
    axis_direction: Option<AxisDirection>,
    keyboard_dismiss_behavior: Option<ScrollViewKeyboardDismissBehavior>,
    style: &mut UiStyle,
    axis: ScrollAxis,
    clip_behavior: ScrollClipBehavior,
    scrollbar_set: bool,
    overscroll_explicit: bool,
) -> (ScrollConfig, ScrollBehaviorSpawnFlags) {
    // WP-2 inheritance markers (see `ScrollBehaviorSpawnFlags::for_builder`).
    let behavior_spawn = ScrollBehaviorSpawnFlags::for_builder(
        config.is_some(),
        physics_set,
        deceleration_set,
        always_scrollable_set,
        physics_policy.is_some(),
        scrollbar_set,
        reverse.is_some() || axis_direction.is_some(),
        keyboard_dismiss_behavior.is_some(),
        overscroll_explicit,
    );
    let mut config = resolve_spawn_config(
        config,
        physics,
        physics_set,
        deceleration_rate,
        deceleration_set,
        scrollbar_always_scrollable,
        always_scrollable_set,
    );
    // The builder's own policy wins over the config's (folded like
    // `resolve_spawn_config` folds a config-carried one).
    inject_builder_policy(&mut config, physics_policy, physics_set);
    inject_builder_direction(&mut config, reverse, axis_direction);
    // The builder's dismiss call wins over the config's (WP-5/FEHL-09).
    if let Some(behavior) = keyboard_dismiss_behavior {
        config.keyboard_dismiss_behavior = behavior;
    }
    apply_shrink_wrap(style, axis, config.shrink_wrap);
    apply_clip_behavior(style, axis, clip_behavior);
    (config, behavior_spawn)
}

/// Applies shrink-wrapping to the root style: main-axis size `Auto` so
/// the view sizes to its content under the host's max constraint
/// (`ShrinkWrappingViewport`, F-02; shared with `CustomScrollView`
/// since WP-26-8/SCROLL-31).
pub(super) const fn apply_shrink_wrap(style: &mut UiStyle, axis: ScrollAxis, shrink_wrap: bool) {
    if !shrink_wrap {
        return;
    }
    if !matches!(axis, ScrollAxis::Horizontal) {
        style.height = Val::Auto;
    }
    if !matches!(axis, ScrollAxis::Vertical) {
        style.width = Val::Auto;
    }
}

/// Applies a pending initial page to the spawn offset.
///
/// Uses `getPixelsFromPage`, including the initial page offset for
/// fractions above 1 (S-16); the state clamp at spawn still bounds it once
/// extents are
/// known. Returns the offset and whether a page was applied (so the pending
/// [`PageSnap::initial_page`] can be cleared).
fn initial_offset_for_page(
    axis: ScrollAxis,
    mut offset: Vec2,
    initial_page: Option<f32>,
    snap: Option<&PageSnap>,
    viewport_extent: Vec2,
) -> (Vec2, bool) {
    let (Some(page), Some(snap)) = (initial_page, snap) else {
        return (offset, false);
    };
    let viewport_main = match axis {
        ScrollAxis::Horizontal => viewport_extent.x,
        _ => viewport_extent.y,
    };
    if snap.resolved_page_extent(viewport_main) <= 0.0 {
        return (offset, false);
    }
    let page_offset = snap.offset_for_page(page, viewport_main, f32::INFINITY);
    match axis {
        ScrollAxis::Horizontal => offset.x = page_offset,
        ScrollAxis::Vertical => offset.y = page_offset,
        ScrollAxis::Both => offset = Vec2::splat(page_offset),
    }
    (offset, true)
}

/// Marker on the content wrapper a [`ScrollView`] parents its children under
/// (found-scroll-sliver WP-3/S-01).
///
/// The wrapper carries the past-edge portion of a bouncing offset as a
/// `UiTransform` translation (written by
/// [`super::sync::sync_scroll_views_system`]), because Bevy clamps
/// [`ScrollPosition`](bevy::ui::ScrollPosition) to the legal range: the
/// in-range travel scrolls through `ScrollPosition` on the root, while the
/// rubber-band travel paints through this node's transform.
///
/// Relative insets were spiked first and are defeated by the scroll-content
/// clamp -- see the sync pass. Query this marker to find a view's content
/// parent; general `ChildOf == root` content queries must now walk through it
/// (the scrollbar overlay stays a direct child of the root).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScrollContentWrapper;

/// Inserts the optional snap policies on a spawned scroll root, each
/// seeded with the spawn offset so the first sync pass does not read
/// the initial position as user movement. A pending initial page that
/// already applied to the spawn offset is cleared.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time snap policies threaded into one insertion helper"
)]
fn insert_snap_policies(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    initial_offset: Vec2,
    initial_page_applied: bool,
    page_snap: Option<PageSnap>,
    fixed_extent_snap: Option<FixedExtentSnap>,
) {
    let last_offset = match axis {
        ScrollAxis::Horizontal => initial_offset.x,
        _ => initial_offset.y,
    };
    if let Some(mut page_snap) = page_snap {
        if initial_page_applied {
            page_snap.initial_page = None;
        }
        page_snap.last_offset = last_offset;
        commands.entity(root).insert(page_snap);
    }
    if let Some(mut fixed_extent_snap) = fixed_extent_snap {
        fixed_extent_snap.last_offset = last_offset;
        commands.entity(root).insert(fixed_extent_snap);
    }
}

/// Applies the clip behaviour to the root style (S-28): `HardEdge`
/// overwrites overflow from the axis mapping; `None` only forces the
/// cross axis visible on the host's styled overflow.
const fn apply_clip_behavior(style: &mut UiStyle, axis: ScrollAxis, clip: ScrollClipBehavior) {
    match clip {
        ScrollClipBehavior::HardEdge => style.overflow = axis.overflow(),
        ScrollClipBehavior::None => match axis {
            ScrollAxis::Horizontal => style.overflow.y = bevy::ui::OverflowAxis::Visible,
            ScrollAxis::Vertical => style.overflow.x = bevy::ui::OverflowAxis::Visible,
            ScrollAxis::Both => {}
        },
    }
}

/// The flex direction a `ScrollView` content wrapper carries.
///
/// Resolved from `axis` + `direction` over the host-styled `base` direction
/// (SCROLL-04/WP-3): a reversed single-axis view flips the wrapper
/// (`Column` -> `ColumnReverse`, `Row` -> `RowReverse`) so content grows
/// against the physical reading direction and the first item anchors at the
/// bottom/right edge.
///
/// Everything else (including [`ScrollAxis::Both`], which flips signs only)
/// keeps `base`.
pub(super) const fn content_wrapper_flex(
    axis: ScrollAxis,
    direction: AxisDirection,
    base: FlexDirection,
) -> FlexDirection {
    if direction.is_reversed() {
        match axis {
            ScrollAxis::Vertical => FlexDirection::ColumnReverse,
            ScrollAxis::Horizontal => FlexDirection::RowReverse,
            ScrollAxis::Both => base,
        }
    } else {
        base
    }
}

/// Spawns the content wrapper under `root` and returns it (S-01/WP-3):
/// children parent here so the sync pass can paint past-edge bouncing
/// overscroll through its relative offset while the root's
/// `ScrollPosition` stays clamped. Same flex direction as the root,
/// auto-sized, never shrunk by the flex parent.
fn spawn_content_wrapper(
    commands: &mut Commands,
    root: Entity,
    flex_direction: FlexDirection,
) -> Entity {
    let wrapper_style = UiStyle {
        flex_direction,
        position_type: PositionType::Relative,
        flex_shrink: 0.0,
        flex_grow: 0.0,
        ..UiStyle::default()
    };
    let wrapper = wrapper_style.spawn_node_entity(commands, Some(root));
    commands.entity(wrapper).insert(ScrollContentWrapper);
    wrapper
}

/// Fluent builder for a clipped, scrollable container.
#[allow(
    clippy::struct_excessive_bools,
    reason = "builder flags are independent spawn-time switches (auto-measure plus explicit-override markers)"
)]
pub struct ScrollView {
    /// Layout and visual style of the container node.
    style: UiStyle,
    /// Children spawned inside the scrolled content area.
    children: Vec<AnyUiElement>,
    /// Axes this view scrolls along.
    axis: ScrollAxis,
    /// Built-in scrollbar overlay options.
    scrollbar: ScrollbarSpec,
    /// Optional initial page applied once the viewport extent is known.
    initial_page: Option<f32>,
    /// Initial scroll offset.
    offset: Vec2,
    /// Initial total content extent.
    content_extent: Vec2,
    /// Initial viewport extent.
    viewport_extent: Vec2,
    /// Smallest legal offset per axis (WP-9/SCROLL-05; default
    /// [`Vec2::ZERO`] = today's `0..=max` range).
    min_extent: Vec2,
    /// One-shot initial-placement fraction (WP-9/SCROLL-05;
    /// default `0.0` = start edge).
    anchor: f32,
    /// Whether extents are measured from layout instead of pinned by the caller.
    auto_measure: bool,
    /// Physics policy of the spawned view.
    physics: ScrollPhysics,
    /// Bouncing deceleration rate of the spawned view.
    deceleration_rate: ScrollDecelerationRate,
    /// Per-view configuration (`None` spawns the default
    /// [`ScrollConfig`]); the builder's explicit physics/deceleration/
    /// always-scrollable calls override the config's values.
    config: Option<ScrollConfig>,
    /// Whether [`Self::physics`] was set explicitly by the host.
    physics_set: bool,
    /// Whether [`Self::deceleration_rate`] was set explicitly.
    deceleration_set: bool,
    /// Whether [`Self::always_scrollable`] was set explicitly.
    always_scrollable_set: bool,
    /// Composable physics policy layered over the config at spawn
    /// (SCROLL-01; wins over any policy the config carries).
    physics_policy: Option<ScrollPhysicsPolicy>,
    /// Viewport clipping behaviour of the spawned view.
    clip_behavior: ScrollClipBehavior,
    /// Restoration key of the spawned view (WP-6/F-15).
    restoration_id: Option<String>,
    /// Restoration bucket scoping `restoration_id` (WP-16/C58/F8).
    restoration_bucket: Option<String>,
    /// Whether the spawned view keeps its offset in the restoration
    /// store (Flutter `keepScrollOffset`; SCROLL-08/WP-4).
    keep_scroll_offset: bool,
    /// Multi-view controller this view attaches to at spawn
    /// (SCROLL-08/WP-4).
    controller: Option<ControllerId>,
    /// Whether the spawned view carries
    /// [`super::control::PrimaryScrollView`] (WP-16 status-bar tap).
    primary: bool,
    /// Whether a scrollbar builder call was used (WP-2 inheritance:
    /// an explicit overlay decision beats the resource switch).
    scrollbar_set: bool,
    /// Overscroll indicator spec from the builder (WP-24-9/
    /// SCROLL-02); `None` paints nothing unless the inherited
    /// `overscroll` switch spawns the default glow.
    overscroll: Option<OverscrollIndicator>,
    /// Builder-explicit reversed flag (WP-3/SCROLL-04): wins over
    /// the config's `reverse` at spawn and blocks resource
    /// inheritance of the direction fields.
    reverse: Option<bool>,
    /// Builder-explicit axis direction (WP-3/SCROLL-04): stamped
    /// onto the resolved config's `axis_direction` at spawn.
    axis_direction: Option<AxisDirection>,
    /// Builder-explicit keyboard-dismiss behavior (WP-5/FEHL-09):
    /// stamped onto the resolved config at spawn and blocking
    /// resource inheritance of that field.
    keyboard_dismiss_behavior: Option<ScrollViewKeyboardDismissBehavior>,
    /// Optional keyboard-increment calculator component inserted on
    /// the root at spawn (WP-5/SCROLL-09).
    keyboard_increment_calculator: Option<KeyboardIncrementCalculator>,
}

impl ScrollView {
    /// Creates an empty scroll view on `axis`.
    ///
    /// The non-scrolling cross axis gets `min_width`/`min_height: 0 px` (and is
    /// clipped, see [`ScrollAxis::overflow`]) so Taffy never grows the view past
    /// its flex parent because of wide content, matching Flutter's
    /// `ScrollView` + `Clip.hardEdge` behaviour.
    #[must_use]
    pub fn new(axis: ScrollAxis) -> Self {
        let (min_width, min_height) = match axis {
            ScrollAxis::Vertical => (Val::Px(0.0), Val::Auto),
            ScrollAxis::Horizontal => (Val::Auto, Val::Px(0.0)),
            ScrollAxis::Both => (Val::Px(0.0), Val::Px(0.0)),
        };
        let style = UiStyle {
            flex_direction: match axis {
                ScrollAxis::Vertical | ScrollAxis::Both => FlexDirection::Column,
                ScrollAxis::Horizontal => FlexDirection::Row,
            },
            overflow: axis.overflow(),
            min_width,
            min_height,
            ..UiStyle::default()
        };
        Self {
            style,
            children: Vec::new(),
            axis,
            scrollbar: ScrollbarSpec::new(),
            initial_page: None,
            offset: Vec2::ZERO,
            content_extent: Vec2::ZERO,
            viewport_extent: Vec2::ZERO,
            min_extent: Vec2::ZERO,
            anchor: 0.0,
            auto_measure: true,
            physics: ScrollPhysics::Clamping,
            deceleration_rate: ScrollDecelerationRate::Normal,
            config: None,
            physics_set: false,
            deceleration_set: false,
            always_scrollable_set: false,
            physics_policy: None,
            clip_behavior: ScrollClipBehavior::HardEdge,
            restoration_id: None,
            restoration_bucket: None,
            keep_scroll_offset: true,
            controller: None,
            primary: false,
            scrollbar_set: false,
            overscroll: None,
            reverse: None,
            axis_direction: None,
            keyboard_dismiss_behavior: None,
            keyboard_increment_calculator: None,
        }
    }

    /// Creates a vertically scrolling container.
    #[must_use]
    pub fn vertical() -> Self {
        Self::new(ScrollAxis::Vertical)
    }

    /// Creates a horizontally scrolling container.
    #[must_use]
    pub fn horizontal() -> Self {
        Self::new(ScrollAxis::Horizontal)
    }

    /// Enables or disables the built-in scrollbar overlay.
    ///
    /// Spawning the overlay does **not** make the thumb visible: like Flutter's
    /// `RawScrollbar`, the thumb starts hidden (`thumbVisibility: false`) and
    /// only fades in while scrolling or hovering the scrollbar strip itself
    /// (not the viewport content). Use [`Self::thumb_visibility`] to pin it
    /// visible.
    #[must_use]
    pub const fn show_scrollbar(mut self, show: bool) -> Self {
        self.scrollbar = self.scrollbar.show_scrollbar(show);
        self.scrollbar_set = true;
        self
    }

    /// Pins the scrollbar thumb visible (Flutter `thumbVisibility: true`).
    ///
    /// This also spawns the overlay, so `.thumb_visibility(true)` is enough to
    /// get a permanently visible scrollbar.
    #[must_use]
    pub const fn thumb_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.thumb_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Paints the scrollbar track whenever the thumb is visible (Flutter
    /// `trackVisibility: true`).
    ///
    /// Flutter asserts that a track cannot be drawn without a thumb, so this
    /// also pins the thumb visible and spawns the overlay.
    #[must_use]
    pub const fn track_visibility(mut self, visible: bool) -> Self {
        self.scrollbar = self.scrollbar.track_visibility(visible);
        self.scrollbar_set = true;
        self
    }

    /// Enables page snapping with an explicit page extent.
    ///
    /// A `page_extent_px` of `0.0` derives the page size from the measured
    /// viewport, matching `PageView`'s default `viewportFraction: 1.0`.
    #[must_use]
    pub const fn page_snap(mut self, page_extent_px: f32) -> Self {
        self.scrollbar = self.scrollbar.page_snap(page_extent_px);
        self
    }

    /// Enables fixed-extent snapping with a fully-built [`FixedExtentSnap`]
    /// configuration (Flutter `FixedExtentScrollPhysics`).
    ///
    /// Releases project through the iOS friction simulation and settle on the
    /// nearest item. Wins over [`Self::page_snap`] when both are set.
    #[must_use]
    pub const fn fixed_extent_snap(mut self, snap: FixedExtentSnap) -> Self {
        self.scrollbar = self.scrollbar.with_fixed_extent_snap(snap);
        self
    }

    /// Enables page snapping with the full Flutter `PageController` shape.
    ///
    /// `initial_page` is applied when the viewport extent is known: immediately
    /// when [`Self::extents`] pins it, or on the first measured layout pass.
    #[must_use]
    pub fn page_view(mut self, initial_page: f32, viewport_fraction: f32) -> Self {
        let snap = PageSnap::from_viewport()
            .with_viewport_fraction(viewport_fraction)
            .with_initial_page(initial_page);
        self.scrollbar = self.scrollbar.with_page_snap(snap);
        self.initial_page = initial_page.is_finite().then_some(initial_page);
        self
    }

    /// Keys this view's offset into the
    /// [`super::control::ScrollRestorationStore`] (Flutter restoration, F-15
    /// simplified).
    ///
    /// The offset is saved whenever scrolling ends and restored on the first
    /// sync pass of a later view spawned with the same id (after
    /// despawn/respawn, scene reload, ...). A saved offset wins over
    /// [`Self::offset`] when present.
    #[must_use]
    pub fn restoration_id(mut self, id: &str) -> Self {
        self.restoration_id = Some(id.to_owned());
        self
    }

    /// Scopes [`Self::restoration_id`] into a named restoration bucket
    /// (Flutter's restoration bucket path; WP-16/C58/F8, SCROLL-08).
    ///
    /// Views sharing an id in different buckets keep independent offsets, so
    /// e.g. each tab restores its own list position. Without a bucket the view
    /// uses the store's default bucket (`""`), keeping pre-bucket ids valid.
    #[must_use]
    pub fn restoration_bucket(mut self, bucket: &str) -> Self {
        self.restoration_bucket = Some(bucket.to_owned());
        self
    }

    /// Sets whether this view's offset participates in restoration (Flutter
    /// `ScrollController.keepScrollOffset`,
    /// `widgets/scroll_controller.dart:96-111`; SCROLL-08/WP-4).
    ///
    /// Defaults to `true`.
    ///
    /// With `false` the offset is neither saved to the
    /// [`super::control::ScrollRestorationStore`] when scrolling ends nor
    /// restored from it on spawn -- the view always starts at its
    /// [`Self::offset`] (Flutter's `initialScrollOffset`-only behaviour).
    /// Explicit page jumps ([`super::control::ScrollToPage`]) are unaffected.
    #[must_use]
    pub const fn keep_scroll_offset(mut self, keep: bool) -> Self {
        self.keep_scroll_offset = keep;
        self
    }

    /// Attaches the spawned view to the multi-view scroll controller `id`
    /// (Flutter `ScrollController.attach`,
    /// `widgets/scroll_controller.dart:250-255`; SCROLL-08/WP-4).
    ///
    /// The root is marked with
    /// [`super::control::ScrollControllerMembership`], reconciled into the
    /// [`super::control::ScrollControllerRegistry`] by the sync pass.
    ///
    /// [`super::control::ScrollToController`] and controller-targeted
    /// [`super::control::ScrollToPage`] requests then drive this view together
    /// with every other view carrying the same id (one controller, many views
    /// -- the Flutter `_positions` fan-out).
    #[must_use]
    pub fn controller(mut self, id: impl Into<ControllerId>) -> Self {
        self.controller = Some(id.into());
        self
    }
    /// Marks the spawned view as the primary scroll view.
    ///
    /// Mirrors Flutter's `primary: true` scroll view under a
    /// `PrimaryScrollController` (`widgets/primary_scroll_controller.dart`):
    /// a [`super::control::ScrollToTop`] request animates it to offset zero
    /// (the iOS status-bar tap, `cupertino/page_scaffold.dart:114-134`).
    ///
    /// Hosts may equally insert [`super::control::PrimaryScrollView`] on the
    /// spawned root directly.
    #[must_use]
    pub const fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Sets the initial scroll offset in logical pixels.
    #[must_use]
    pub const fn offset(mut self, offset: Vec2) -> Self {
        self.offset = offset;
        self
    }

    /// Sets the initial viewport and content extents in logical pixels.
    ///
    /// Pinned extents disable automatic measurement from [`bevy::ui::ComputedNode`], which
    /// keeps headless harnesses and content sized outside of the UI layout pass
    /// deterministic.
    #[must_use]
    pub const fn extents(mut self, viewport: Vec2, content: Vec2) -> Self {
        self.viewport_extent = viewport;
        self.content_extent = content;
        self.auto_measure = false;
        self
    }

    /// Sets the smallest legal offset per axis (Flutter
    /// `ScrollMetrics.minScrollExtent`; found-scroll-sliver WP-9/SCROLL-05).
    ///
    /// The default [`Vec2::ZERO`] keeps today's `0..=max` range. A negative
    /// component extends the legal range below zero (the centered-viewport
    /// case): the state holds negative offsets, and
    /// clamps/`extent_*`/`at_edge`/`shouldAcceptUserOffset` all read
    /// `min..=max`.
    ///
    /// The sync pass paints the negative share through the content wrapper
    /// because Bevy clamps [`ScrollPosition`](bevy::ui::ScrollPosition) at `0`.
    /// Non-finite components read as `0`; the effective minimum never exceeds
    /// the maximum (see [`ScrollViewState::finite_min_offset`]).
    #[must_use]
    pub const fn min_extent(mut self, min_extent: Vec2) -> Self {
        self.min_extent = min_extent;
        self
    }

    /// Sets the one-shot initial-placement fraction (Flutter's viewport
    /// `anchor`, simplified; WP-9/SCROLL-05).
    ///
    /// `0.0` (the default) starts at the minimum edge -- today's behaviour.
    /// A positive value places the initial offset at
    /// `min + anchor * (max - min)` on each scroll axis once the extents are
    /// first measured (immediately at spawn when [`Self::extents`] pins
    /// them), so `0.5` starts centered and `1.0` starts at the end.
    ///
    /// Values clamp into `0.0..=1.0`; non-finite values read as `0.0`. An
    /// initial page ([`Self::page_view`]) outranks the anchor, as does a
    /// restored offset.
    ///
    /// This is not Flutter's center-sliver paint placement (there is no
    /// center sliver in a flex view) -- see [`ScrollViewState::anchor`].
    #[must_use]
    pub const fn anchor(mut self, anchor: f32) -> Self {
        self.anchor = anchor;
        self
    }

    /// Sets the viewport clipping behaviour (Flutter `ScrollView.clipBehavior`,
    /// default `HardEdge`; S-28).
    ///
    /// `HardEdge` (default) overwrites the root's `overflow` from the axis
    /// mapping at spawn, as before. `None` leaves the host's styled overflow
    /// alone except for forcing the cross axis to `Visible`, so cross-axis
    /// overhang paints outside the viewport.
    ///
    /// Flutter's `Clip.antiAlias` collapses to the same `Visible` -- Bevy has
    /// no anti-aliased clip mode.
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: ScrollClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Sets the scroll physics policy (Flutter `ScrollView.physics`).
    ///
    /// [`ScrollPhysics::NeverScrollable`] blocks mouse-wheel input while
    /// programmatic [`ScrollViewState::jump_to`] and
    /// [`ScrollViewState::animate_to`] keep working.
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = physics;
        self.physics_set = true;
        self
    }

    /// Sets the composable physics policy (SCROLL-01).
    ///
    /// Fling-distance, drag-start-threshold, implicit/selection-edge
    /// scrolling, always-scrollable, spring, and deferred-loading overrides
    /// are flattened onto the spawned state (see [`ScrollPhysicsPolicy`]).
    ///
    /// Wins over a policy carried by [`Self::scroll_config`]; the builder's
    /// explicit [`Self::physics`] call still outranks the policy's base
    /// physics.
    #[must_use]
    pub fn physics_policy(mut self, policy: ScrollPhysicsPolicy) -> Self {
        self.physics_policy = Some(policy);
        self
    }

    /// Sets the per-view [`ScrollConfig`].
    ///
    /// The config covers drag devices, slop overrides, axis modifiers,
    /// reverse, safe area, shrink-wrap, and the preset platform physics. The
    /// builder's own `physics(...)` / `deceleration_rate(...)` /
    /// `always_scrollable(...)` calls, when used, override the config's
    /// corresponding fields at spawn.
    ///
    /// A config is spawned on every root regardless (the default when this is
    /// never called), so hosts can also insert or mutate [`ScrollConfig`] on
    /// the live entity.
    #[must_use]
    pub fn scroll_config(mut self, config: ScrollConfig) -> Self {
        self.config = Some(config);
        self
    }

    /// Sets the reversed-axis flag (Flutter `ScrollView.reverse`,
    /// `widgets/scroll_view.dart:129,439-440`; SCROLL-04/WP-3).
    ///
    /// On a single-axis view this flips the content wrapper to the reverse
    /// flex direction: the first child anchors at the bottom (`Vertical`) or
    /// right (`Horizontal`) edge and growth runs against the reading
    /// direction, while wheel/drag/keyboard signs follow the derived
    /// [`AxisDirection`].
    ///
    /// The builder call wins over the config's `reverse` at spawn and blocks
    /// the app-wide resource from inheriting the direction fields.
    #[must_use]
    pub const fn reverse(mut self, reverse: bool) -> Self {
        self.reverse = Some(reverse);
        self
    }

    /// Pins the concrete [`AxisDirection`] (Flutter `ScrollView.axisDirection`
    /// as resolved by `getDirection`; SCROLL-04/WP-3).
    ///
    /// Wins over [`Self::reverse`] and the config's derivation when the
    /// direction lies on this view's axis; a mismatched-axis direction is
    /// ignored at resolution time (see [`ScrollConfig::axis_direction_for`]).
    ///
    /// Use it to express an RTL horizontal start ([`AxisDirection::Left`])
    /// without a `Directionality` concept in the crate.
    #[must_use]
    pub const fn axis_direction(mut self, direction: AxisDirection) -> Self {
        self.axis_direction = Some(direction);
        self
    }

    /// Sets when a drag dismisses the keyboard (Flutter
    /// `ScrollView.keyboardDismissBehavior`; WP-5/FEHL-09).
    ///
    /// With [`ScrollViewKeyboardDismissBehavior::OnDrag`], the first drag
    /// update that starts scrolling this view clears Bevy's `InputFocus`
    /// (never the focus-scope authority; exempt subtrees keep their focus).
    ///
    /// The builder call wins over the config's field at spawn and blocks
    /// resource inheritance.
    #[must_use]
    pub const fn keyboard_dismiss_behavior(
        mut self,
        behavior: ScrollViewKeyboardDismissBehavior,
    ) -> Self {
        self.keyboard_dismiss_behavior = Some(behavior);
        self
    }

    /// Installs the keyboard-increment calculator (Flutter
    /// `Scrollable.incrementCalculator`; WP-5/SCROLL-09).
    ///
    /// The closure sizes arrow/page keyboard steps from
    /// [`ScrollIncrementDetails`], replacing the 50 px / 80 % defaults.
    ///
    /// It is inserted as a [`KeyboardIncrementCalculator`] component on the
    /// spawned root, so hosts can equally insert or replace it on the live
    /// entity.
    #[must_use]
    pub fn keyboard_increment_calculator<F>(mut self, calculator: F) -> Self
    where
        F: Fn(ScrollIncrementDetails) -> f32 + Send + Sync + 'static,
    {
        self.keyboard_increment_calculator = Some(KeyboardIncrementCalculator::new(calculator));
        self
    }

    /// Accepts user scrolling even when the content fits the viewport
    /// (Flutter's `AlwaysScrollableScrollPhysics`).
    ///
    /// Defaults to `false`: a measured fits-content view rejects user drags at
    /// offset `0.0` (see [`ScrollViewState::should_accept_user_offset`]).
    #[must_use]
    pub const fn always_scrollable(mut self, always_scrollable: bool) -> Self {
        self.scrollbar = self.scrollbar.always_scrollable(always_scrollable);
        self.always_scrollable_set = true;
        self
    }

    /// Sets the deceleration rate used by bouncing overscroll friction.
    #[must_use]
    pub const fn deceleration_rate(mut self, rate: ScrollDecelerationRate) -> Self {
        self.deceleration_rate = rate;
        self.deceleration_set = true;
        self
    }

    /// Overrides the resting and hovered scrollbar thumb thickness in logical
    /// pixels (Flutter `RawScrollbar.thickness`).
    ///
    /// Values are sanitized when the scrollbar is spawned; see
    /// [`super::scrollbar::ScrollbarVisibility::with_thickness`].
    #[must_use]
    pub const fn scrollbar_thickness(mut self, base_px: f32, hover_px: f32) -> Self {
        self.scrollbar = self.scrollbar.thickness(base_px, hover_px);
        self
    }

    /// Overrides the spawned scrollbar's thumb and track colors
    /// (Flutter `RawScrollbar.thumbColor` / `trackColor`).
    #[must_use]
    pub const fn scrollbar_colors(mut self, thumb: Color, track: Color) -> Self {
        self.scrollbar = self.scrollbar.colors(thumb, track);
        self
    }

    /// Overrides the spawned scrollbar's minimum thumb length in logical
    /// pixels (Flutter `RawScrollbar.minThumbLength`).
    ///
    /// Defaults to the `RawScrollbar` value (`18 dp`, WP-9/S-19); pass
    /// [`super::constants::MATERIAL_SCROLLBAR_MIN_THUMB_DP`] (`48 dp`) for the
    /// Material default.
    #[must_use]
    pub const fn scrollbar_min_thumb_length(mut self, length_px: f32) -> Self {
        self.scrollbar = self.scrollbar.min_thumb_length(length_px);
        self
    }

    /// Overrides the spawned scrollbar's minimum thumb length while
    /// overscrolling in logical pixels (Flutter
    /// `RawScrollbar.minOverscrollLength`; WP-8/SCROLL-15).
    ///
    /// `None` (the default) resolves to the regular minimum thumb
    /// length; pass `Some(8.0)` for the Cupertino floor. Values are
    /// sanitized when the scrollbar is spawned; see
    /// [`super::scrollbar::ScrollbarVisibility::with_min_overscroll_length`].
    #[must_use]
    pub const fn scrollbar_min_overscroll_length(mut self, length_px: Option<f32>) -> Self {
        self.scrollbar = self.scrollbar.min_overscroll_length(length_px);
        self
    }

    /// Sets the spawned scrollbar's main-axis margin at both track
    /// ends in logical pixels (Flutter `Scrollbar.mainAxisMargin`;
    /// WP-8/FEHL-06).
    ///
    /// The thumb then travels only within the traversable track
    /// (`trackLength - 2 * margin`). Defaults to `0` (Cupertino
    /// uses `3 dp`); negative/non-finite values resolve to `0`.
    #[must_use]
    pub const fn scrollbar_main_axis_margin(mut self, margin_px: f32) -> Self {
        self.scrollbar = self.scrollbar.main_axis_margin(margin_px);
        self
    }

    /// Sets the spawned scrollbar's cross-axis margin from the
    /// pinned viewport edge in logical pixels (Flutter
    /// `Scrollbar.crossAxisMargin`; WP-8/FEHL-06).
    ///
    /// Defaults to `0` (flush with the edge; Material uses `2 dp`
    /// off Android, Cupertino `3 dp`); negative/non-finite values
    /// resolve to `0`.
    #[must_use]
    pub const fn scrollbar_cross_axis_margin(mut self, margin_px: f32) -> Self {
        self.scrollbar = self.scrollbar.cross_axis_margin(margin_px);
        self
    }

    /// Overrides the spawned scrollbar's hovered thumb color (the endpoint
    /// of Flutter's `200 ms` hover `Color.lerp`).
    #[must_use]
    pub const fn scrollbar_hover_color(mut self, hover: Color) -> Self {
        self.scrollbar = self.scrollbar.hover_color(hover);
        self
    }

    /// Overrides the spawned scrollbar's dragged thumb color (the Material
    /// `WidgetState.dragged` endpoint, painted immediately while the native
    /// thumb is dragged). Without it the hover color is used while dragging.
    #[must_use]
    pub const fn scrollbar_drag_color(mut self, drag: Color) -> Self {
        self.scrollbar = self.scrollbar.drag_color(drag);
        self
    }

    /// Overrides the spawned scrollbar's thumb corner radius in logical
    /// pixels (WP-9/S-19; the raw default is square, `0`).
    #[must_use]
    pub const fn scrollbar_corner_radius(mut self, radius_px: f32) -> Self {
        self.scrollbar = self.scrollbar.corner_radius(radius_px);
        self
    }

    /// Overrides the spawned scrollbar's track padding at both ends of
    /// the track axis in logical pixels (WP-9/S-20).
    #[must_use]
    pub const fn scrollbar_padding(mut self, start_px: f32, end_px: f32) -> Self {
        self.scrollbar = self.scrollbar.padding(start_px, end_px);
        self
    }

    /// Sets which viewport edge the spawned scrollbar track pins to
    /// (WP-9/S-20; default trailing edge).
    #[must_use]
    pub const fn scrollbar_side(mut self, side: ScrollbarSide) -> Self {
        self.scrollbar = self.scrollbar.side(side);
        self
    }

    /// Sets the overscroll indicator paint (Flutter
    /// `ScrollBehavior.buildOverscrollIndicator`; WP-24-9/SCROLL-02).
    ///
    /// [`OverscrollIndicatorMode::Glow`] spawns the edge-glow nodes
    /// in the default glow color (see
    /// [`Self::overscroll_glow_color`]);
    /// [`OverscrollIndicatorMode::Stretch`] paints through the
    /// content wrapper transform the sync pass already owns;
    /// `None` (the default, and this call with `mode: None`) paints
    /// nothing. An explicit builder call wins over the inherited
    /// [`super::behavior::ScrollBehaviorResource::overscroll`]
    /// switch.
    #[must_use]
    pub const fn overscroll_indicator(mut self, mode: OverscrollIndicatorMode) -> Self {
        self.overscroll = Some(OverscrollIndicator::new(mode));
        self
    }

    /// Sets the overscroll glow color (Flutter
    /// `GlowingOverscrollIndicator.color`; WP-24-9/SCROLL-02).
    ///
    /// Updates the color of the builder's indicator spec, creating
    /// a glow spec when none was set (the color's alpha is ignored,
    /// as in Flutter). Counts as an explicit builder decision
    /// against the inherited `overscroll` switch.
    #[must_use]
    pub const fn overscroll_glow_color(mut self, color: Color) -> Self {
        match &mut self.overscroll {
            Some(spec) => spec.color = color,
            None => self.overscroll = Some(OverscrollIndicator::glow(color)),
        }
        self
    }
}

impl Default for ScrollView {
    fn default() -> Self {
        Self::vertical()
    }
}

impl Styled for ScrollView {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for ScrollView {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

/// Builds and clamps the initial [`ScrollViewState`] for [`ScrollView::spawn_into`].
#[allow(
    clippy::too_many_arguments,
    clippy::fn_params_excessive_bools,
    reason = "spawn-time builder fields threaded into the initial-state builder"
)]
fn build_initial_scroll_state(
    axis: ScrollAxis,
    offset: Vec2,
    content_extent: Vec2,
    viewport_extent: Vec2,
    min_extent: Vec2,
    anchor: f32,
    show_scrollbar: bool,
    auto_measure: bool,
    config: &ScrollConfig,
    restoration_id: Option<String>,
    restoration_bucket: Option<String>,
    keep_scroll_offset: bool,
    behavior_spawn: ScrollBehaviorSpawnFlags,
    initial_page_applied: bool,
) -> ScrollViewState {
    // WP-9: an applied initial page outranks the anchor (both
    // position the spawn offset; the page is the more specific
    // builder call).
    let anchor = if initial_page_applied { 0.0 } else { anchor };
    let mut state = ScrollViewState {
        axis,
        axis_direction: config.axis_direction_for(axis),
        offset,
        content_extent,
        viewport_extent,
        min_extent: super::state_extents::sanitize_min_extent(min_extent),
        anchor: super::state_extents::sanitize_anchor(anchor),
        anchor_pending: super::state_extents::sanitize_anchor(anchor) > 0.0,
        show_scrollbar,
        auto_measure,
        physics: config.physics,
        deceleration_rate: config.deceleration_rate,
        always_scrollable: config.always_scrollable,
        measured_extents: ScrollExtentsMeasured {
            viewport_x: viewport_extent.x > 0.0,
            viewport_y: viewport_extent.y > 0.0,
            content_x: content_extent.x > 0.0,
            content_y: content_extent.y > 0.0,
        },
        restoration_id,
        restoration_bucket,
        keep_scroll_offset,
        behavior_spawn,
        behavior_spawn_config: Some(config.clone()),
        ..ScrollViewState::default()
    };
    state.apply_effective_physics(&config.effective_physics());
    state.clamp_offset();
    // WP-9: with pinned extents the anchor placement applies right
    // away (measured axes only); auto-measured views stay pending
    // until the first `measure_from_computed`/`set_extents` pass.
    state.apply_anchor_if_pending();
    state.last_notified_offset = state.offset;
    state
}

/// Builds the spawned [`ScrollView`] state.
///
/// Applies a pending initial page, then builds and finalizes the initial
/// state (extracted from `spawn_into`).
///
/// Returns the state, the initial offset, the wrapper flex direction, and
/// whether the initial page applied to the offset.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time builder fields threaded into one state builder"
)]
fn build_spawn_state(
    axis: ScrollAxis,
    offset: Vec2,
    initial_page: Option<f32>,
    content_extent: Vec2,
    viewport_extent: Vec2,
    min_extent: Vec2,
    anchor: f32,
    scrollbar: &ScrollbarSpec,
    auto_measure: bool,
    config: &ScrollConfig,
    restoration_id: Option<String>,
    restoration_bucket: Option<String>,
    keep_scroll_offset: bool,
    behavior_spawn: ScrollBehaviorSpawnFlags,
    style_flex: FlexDirection,
) -> (ScrollViewState, Vec2, FlexDirection, bool) {
    let (offset, initial_page_applied) = initial_offset_for_page(
        axis,
        offset,
        initial_page,
        scrollbar.page_snap.as_ref(),
        viewport_extent,
    );
    let mut state = build_initial_scroll_state(
        axis,
        offset,
        content_extent,
        viewport_extent,
        min_extent,
        anchor,
        scrollbar.show,
        auto_measure,
        config,
        restoration_id,
        restoration_bucket,
        keep_scroll_offset,
        behavior_spawn,
        initial_page_applied,
    );
    let (initial_offset, wrapper_flex) = finalize_spawn_state(
        &mut state,
        scrollbar.page_snap.is_some(),
        config,
        style_flex,
        axis,
    );
    (state, initial_offset, wrapper_flex, initial_page_applied)
}

impl IntoUiElement for ScrollView {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let Self {
            mut style,
            children,
            axis,
            scrollbar,
            initial_page,
            offset,
            content_extent,
            viewport_extent,
            min_extent,
            anchor,
            auto_measure,
            physics,
            deceleration_rate,
            config,
            physics_set,
            deceleration_set,
            always_scrollable_set,
            physics_policy,
            clip_behavior,
            restoration_id,
            restoration_bucket,
            keep_scroll_offset,
            controller,
            primary,
            scrollbar_set,
            overscroll,
            reverse,
            axis_direction,
            keyboard_dismiss_behavior,
            keyboard_increment_calculator: increment_calculator,
        } = self;
        let (config, behavior_spawn) = resolve_builder_spawn(
            config,
            physics,
            physics_set,
            deceleration_rate,
            deceleration_set,
            scrollbar.always_scrollable,
            always_scrollable_set,
            physics_policy,
            reverse,
            axis_direction,
            keyboard_dismiss_behavior,
            &mut style,
            axis,
            clip_behavior,
            scrollbar_set,
            overscroll.is_some(),
        );
        let root = style.spawn_node_entity(commands, parent);

        let (state, initial_offset, wrapper_flex, initial_page_applied) = build_spawn_state(
            axis,
            offset,
            initial_page,
            content_extent,
            viewport_extent,
            min_extent,
            anchor,
            &scrollbar,
            auto_measure,
            &config,
            restoration_id,
            restoration_bucket,
            keep_scroll_offset,
            behavior_spawn,
            style.flex_direction,
        );
        insert_scroll_view_root(
            commands,
            root,
            state,
            config,
            initial_offset,
            style.pickable_ignore,
        );
        apply_spawn_markers(commands, root, primary, controller, increment_calculator);

        insert_view_snap_and_scrollbar(
            commands,
            root,
            axis,
            initial_offset,
            initial_page_applied,
            scrollbar.page_snap,
            scrollbar.fixed_extent_snap,
            &scrollbar,
            overscroll.as_ref(),
        );

        spawn_wrapper_and_children(commands, root, wrapper_flex, children);

        root
    }
}

/// Spawns the content wrapper under a freshly built scroll root
/// and parents the builder's children under it (extracted from
/// `spawn_into`).
fn spawn_wrapper_and_children(
    commands: &mut Commands,
    root: Entity,
    wrapper_flex: FlexDirection,
    children: Vec<AnyUiElement>,
) {
    let wrapper = spawn_content_wrapper(commands, root, wrapper_flex);
    for child in children {
        child.spawn_into(commands, Some(wrapper));
    }
}

/// Inserts the root components of a spawned [`ScrollView`].
///
/// Inserts state, position, config, and the WP-7 a11y node, plus
/// pickable/safe-area and drag-observer registration.
///
/// Deliberately **no** stock `bevy_ui_widgets::ScrollArea` (see the module
/// docs): `handle_mouse_wheel_scroll_system` is the sole wheel consumer here,
/// and the stock observer would write `ScrollPosition` on a pan's `Ended`
/// phase, which `sync_scroll_views_system` would adopt as native input and
/// immediately stop the seeded ballistic coast.
fn insert_scroll_view_root(
    commands: &mut Commands,
    root: Entity,
    mut state: ScrollViewState,
    config: ScrollConfig,
    initial_offset: Vec2,
    pickable_ignore: bool,
) {
    let safe_area = config.safe_area;
    // Paint-mirrored roots (SCROLL-04/WP-3) spawn with the mirrored
    // `ScrollPosition` (`max - pixels` over the spawn extents; the
    // sync pass rewrites it once extents are measured) and record
    // it as their own last write so adoption never re-reads it.
    let initial_scroll_position = state.mirror_scroll_position(initial_offset);
    state.last_written_scroll_position = initial_scroll_position;
    commands.entity(root).insert((
        ScrollPosition(initial_scroll_position),
        state,
        RelativeCursorPosition::default(),
        config,
        // WP-7/F-06: every scroll root is an AccessKit scroll view
        // whose scroll position/extents the a11y sync mirrors.
        super::ensure_visible::scroll_accessibility_node(),
    ));
    if safe_area {
        commands.entity(root).insert(SafeAreaNode::new());
    }
    insert_root_pickable(commands, root, pickable_ignore);
    register_scroll_drag_observers(commands, root);
}

/// Inserts the optional snap policies on a spawned [`ScrollView`] root
/// and spawns its built-in scrollbar overlay when requested.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn-time snap policies threaded into one insertion helper"
)]
fn insert_view_snap_and_scrollbar(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    initial_offset: Vec2,
    initial_page_applied: bool,
    page_snap: Option<PageSnap>,
    fixed_extent_snap: Option<FixedExtentSnap>,
    scrollbar: &ScrollbarSpec,
    overscroll: Option<&OverscrollIndicator>,
) {
    insert_snap_policies(
        commands,
        root,
        axis,
        initial_offset,
        initial_page_applied,
        page_snap,
        fixed_extent_snap,
    );
    if scrollbar.show {
        spawn_scrollbars_for_axis(commands, root, axis, scrollbar, initial_offset);
    }
    if let Some(spec) = overscroll {
        spawn_overscroll_indicator(commands, root, axis, *spec);
    }
}

/// Spawns the built-in scrollbar overlay for a view axis (WP-9/S-20:
/// a `Both` view gets one bar per axis, each gated on its own axis'
/// scrollable range in the sync pass). Also used by the WP-2
/// inheritance pass to spawn the resource-default overlay.
pub(super) fn spawn_scrollbars_for_axis(
    commands: &mut Commands,
    root: Entity,
    axis: ScrollAxis,
    scrollbar: &ScrollbarSpec,
    initial_offset: Vec2,
) {
    match axis {
        ScrollAxis::Both => {
            spawn_scrollbar(
                commands,
                root,
                ScrollAxis::Vertical,
                scrollbar.build(ScrollAxis::Vertical, initial_offset),
            );
            spawn_scrollbar(
                commands,
                root,
                ScrollAxis::Horizontal,
                scrollbar.build(ScrollAxis::Horizontal, initial_offset),
            );
        }
        single => {
            spawn_scrollbar(
                commands,
                root,
                single,
                scrollbar.build(single, initial_offset),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shrink_wrap_releases_every_scroll_axis() {
        use super::{ScrollAxis, UiStyle, Val, apply_shrink_wrap};
        for (axis, width_auto, height_auto) in [
            (ScrollAxis::Vertical, false, true),
            (ScrollAxis::Horizontal, true, false),
            (ScrollAxis::Both, true, true),
        ] {
            let mut style = UiStyle {
                width: Val::Px(10.0),
                height: Val::Px(10.0),
                ..UiStyle::default()
            };
            apply_shrink_wrap(&mut style, axis, true);
            assert_eq!(style.width == Val::Auto, width_auto, "{axis:?}");
            assert_eq!(style.height == Val::Auto, height_auto, "{axis:?}");
        }
    }

    use bevy::MinimalPlugins;
    use bevy::app::App;
    use bevy::ecs::entity::Entity;
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::query::With;
    use bevy::ui_widgets::{ScrollArea, Scrollbar, ScrollbarThumb as UiScrollbarThumb};

    use crate::IntoUiElement;
    use crate::scroll::{ScrollView, ScrollViewScrollbarThumb, ScrollViewScrollbarTrack};

    #[test]
    #[allow(
        clippy::expect_used,
        reason = "test assertion on the spawned scrollbar tree"
    )]
    fn scroll_view_spawns_scrollbar_without_stock_scroll_area() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));

        let root = {
            let mut commands = app.world_mut().commands();
            let root = ScrollView::vertical()
                .show_scrollbar(true)
                .spawn_into(&mut commands, None);
            app.world_mut().flush();
            root
        };

        // Deliberately no stock `ScrollArea`: its phase-blind wheel observer
        // writes `ScrollPosition` directly and would kill a seeded trackpad-pan
        // coast in `sync_scroll_views_system`.
        assert!(
            !app.world().entity(root).contains::<ScrollArea>(),
            "ScrollView roots must not carry the stock ScrollArea wheel consumer"
        );

        let mut tracks = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollViewScrollbarTrack>>();
        let track = tracks
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == root).then_some(entity))
            .expect("scrollbar track should be a child of the scroll view");
        // WP-9/S-21: the built-in bar owns its interaction — no native
        // `Scrollbar` paging/drag observers on the track or thumb.
        assert!(
            !app.world().entity(track).contains::<Scrollbar>(),
            "built-in track must not carry the native Scrollbar widget (WP-9)"
        );

        let mut thumbs = app
            .world_mut()
            .query_filtered::<(Entity, &ChildOf), With<ScrollViewScrollbarThumb>>();
        let thumb = thumbs
            .iter(app.world())
            .find_map(|(entity, child_of)| (child_of.parent() == track).then_some(entity))
            .expect("thumb should be a child of the track");
        assert!(
            !app.world().entity(thumb).contains::<UiScrollbarThumb>(),
            "built-in thumb is a plain node since WP-9/S-21"
        );
    }
}

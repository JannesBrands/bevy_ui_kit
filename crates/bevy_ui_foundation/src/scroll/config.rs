//! Per-view scroll configuration: devices, slops, modifiers, and presets
//! (Flutter `ScrollConfiguration`/`ScrollBehavior`,
//! `widgets/scroll_configuration.dart:87-275`; found-scroll-sliver WP-4).

use super::physics::ScrollAxis;
use super::physics::ScrollDecelerationRate;
use super::physics::ScrollPhysics;
use super::policy::EffectiveScrollPhysics;
use super::policy::ScrollPhysicsPolicy;
use crate::input::GesturePointerKind;
use bevy::ecs::component::Component;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;

/// Pointer device families that may drive a scroll view
/// (Flutter's `dragDevices` set, `PointerDeviceKind`).
///
/// Gated per view by [`ScrollConfig::drag_devices`]: pointer drags filter
/// on the press's [`GesturePointerKind`], and phased trackpad pans filter
/// on [`Self::TrackpadPan`].
///
/// Bevy exposes no stylus pointer kind, so
/// [`Self::Pen`] gates the `Unknown`/custom kind (which resolves slops
/// like touch, as Flutter's `unknown` does) — see
/// [`ScrollConfig::device_for_kind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScrollDragDevice {
    /// The mouse pointer (`PointerDeviceKind.mouse`).
    Mouse,
    /// Touch pointers (`PointerDeviceKind.touch`).
    Touch,
    /// Stylus/custom pointers (`PointerDeviceKind.stylus`; Bevy reports
    /// these as [`GesturePointerKind::Unknown`]).
    Pen,
    /// Two-finger trackpad pans (`PointerDeviceKind.trackpad`).
    TrackpadPan,
}

/// Bitflags of [`ScrollDragDevice`]s allowed to scroll a view
/// (Flutter's `Set<PointerDeviceKind> dragDevices`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ScrollDragDevices(u8);

impl ScrollDragDevices {
    const MOUSE_BIT: u8 = 1 << 0;
    const TOUCH_BIT: u8 = 1 << 1;
    const PEN_BIT: u8 = 1 << 2;
    const TRACKPAD_PAN_BIT: u8 = 1 << 3;

    /// No devices: the view never scrolls from pointer input.
    pub const NONE: Self = Self(0);
    /// Only the mouse.
    pub const MOUSE: Self = Self(Self::MOUSE_BIT);
    /// Only touch pointers.
    pub const TOUCH: Self = Self(Self::TOUCH_BIT);
    /// Only stylus/custom pointers.
    pub const PEN: Self = Self(Self::PEN_BIT);
    /// Only two-finger trackpad pans.
    pub const TRACKPAD_PAN: Self = Self(Self::TRACKPAD_PAN_BIT);
    /// Every device (the crate default: mouse drags scroll, unlike
    /// Flutter's touch-only default — see [`ScrollConfig`]).
    pub const ALL: Self =
        Self(Self::MOUSE_BIT | Self::TOUCH_BIT | Self::PEN_BIT | Self::TRACKPAD_PAN_BIT);

    /// Creates a set from raw bits (unknown bits are preserved).
    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    /// Returns the raw flag bits.
    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Returns `true` when no device is allowed.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` when `device` is allowed.
    #[must_use]
    pub const fn contains(self, device: ScrollDragDevice) -> bool {
        let bit = match device {
            ScrollDragDevice::Mouse => Self::MOUSE_BIT,
            ScrollDragDevice::Touch => Self::TOUCH_BIT,
            ScrollDragDevice::Pen => Self::PEN_BIT,
            ScrollDragDevice::TrackpadPan => Self::TRACKPAD_PAN_BIT,
        };
        self.0 & bit == bit
    }

    /// Returns this set with `device` removed.
    #[must_use]
    pub const fn without(self, device: ScrollDragDevice) -> Self {
        let bit = match device {
            ScrollDragDevice::Mouse => Self::MOUSE_BIT,
            ScrollDragDevice::Touch => Self::TOUCH_BIT,
            ScrollDragDevice::Pen => Self::PEN_BIT,
            ScrollDragDevice::TrackpadPan => Self::TRACKPAD_PAN_BIT,
        };
        Self(self.0 & !bit)
    }

    /// Returns this set with `device` added.
    #[must_use]
    pub const fn with_device(self, device: ScrollDragDevice) -> Self {
        let bit = match device {
            ScrollDragDevice::Mouse => Self::MOUSE_BIT,
            ScrollDragDevice::Touch => Self::TOUCH_BIT,
            ScrollDragDevice::Pen => Self::PEN_BIT,
            ScrollDragDevice::TrackpadPan => Self::TRACKPAD_PAN_BIT,
        };
        Self(self.0 | bit)
    }
}

impl std::ops::BitOr for ScrollDragDevices {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl std::ops::BitOrAssign for ScrollDragDevices {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Explicit platform selector for [`ScrollConfig::platform`].
///
/// The foundation never auto-detects the OS (`cfg(target_os)` would
/// couple a design-system-agnostic crate to build-host assumptions);
/// hosts pass the platform they ship on, and the design-system layers
/// expose their own convenience helpers on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ScrollPlatform {
    /// Android (Flutter default for `android`): clamping physics.
    Android,
    /// Fuchsia: clamping physics.
    Fuchsia,
    /// iOS: bouncing physics, normal deceleration.
    Ios,
    /// Linux: clamping physics.
    Linux,
    /// macOS: bouncing physics, fast deceleration.
    MacOs,
    /// Windows: clamping physics.
    Windows,
}

impl ScrollPlatform {
    /// Returns `true` for the desktop platforms whose scrollbar
    /// thumb-drag rules forbid overscroll and release flings
    /// (Fuchsia/Linux/macOS/Windows; Flutter's platform switches in
    /// `widgets/scrollbar.dart:1755-1768` and `:1895-1898` —
    /// found-scroll-sliver WP-8/SCROLL-14).
    #[must_use]
    pub const fn is_desktop(self) -> bool {
        matches!(
            self,
            Self::Fuchsia | Self::Linux | Self::MacOs | Self::Windows
        )
    }
}

/// Direction of travel along a scroll view's axis (Flutter
/// `AxisDirection`, `painting/basic_types.dart:209-277`;
/// found-scroll-sliver SCROLL-04/WP-3).
///
/// The concrete direction is derived from the view's [`ScrollAxis`]
/// plus [`ScrollConfig::reverse`]
/// (`ScrollView.getDirection`, `widgets/scroll_view.dart:439-440`):
/// a vertical view is [`Self::Down`] (or [`Self::Up`] when reversed),
/// a horizontal one [`Self::Right`] (or [`Self::Left`] when reversed).
///
/// [`ScrollConfig::axis_direction`] may pin a direction explicitly;
/// an explicit value whose axis does not match the view's axis is
/// ignored in favour of the derivation.
///
/// There is deliberately no
/// locale/`Directionality` auto-derivation (an RTL horizontal view is
/// expressed as [`Self::Left`] explicitly or via `reverse`) — this
/// crate has no ambient text-direction concept to derive one from.
///
/// Offsets stay in Flutter *pixels* space (`0` at the start edge,
/// maximum at the end edge) for every direction: [`Self::Up`] and
/// [`Self::Left`] only say the start edge is physically at the
/// bottom/right.
///
/// The sign helpers below translate physical input
/// (pointer travel, wheel deltas, keyboard intents) into that pixels
/// space; the sync pass mirrors the painted
/// [`bevy::ui::ScrollPosition`] (`max - pixels`) and flips the
/// content wrapper to the reverse flex direction for reversed
/// single-axis views so the first item paints anchored at the
/// bottom/right edge, exactly like Flutter's reversed viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum AxisDirection {
    /// Vertical, zero at the bottom, positive values above it
    /// (Flutter `ListView(reverse: true)`).
    Up,
    /// Horizontal, zero on the left, positive values to the right.
    Right,
    /// Vertical, zero at the top, positive values below it (the
    /// ordinary vertical list).
    #[default]
    Down,
    /// Horizontal, zero on the right, positive values to the left
    /// (reversed horizontal, or an RTL horizontal list).
    Left,
}

impl AxisDirection {
    /// Derives the direction for `axis` and a `reverse` flag
    /// (Flutter `getAxisDirectionFromAxisReverseAndDirectionality`
    /// without the directionality input, `widgets/scroll_view.dart:430-440`).
    ///
    /// [`ScrollAxis::Both`] has no single travel direction; it
    /// derives the vertical direction (`Down`/`Up`), which is also
    /// the direction the crate's wheel/drag sign flips key on (both
    /// components flip together, as the pre-WP-3 `reverse` bool did).
    #[must_use]
    pub const fn from_axis_and_reverse(axis: ScrollAxis, reverse: bool) -> Self {
        match axis {
            ScrollAxis::Horizontal => {
                if reverse {
                    Self::Left
                } else {
                    Self::Right
                }
            }
            ScrollAxis::Vertical | ScrollAxis::Both => {
                if reverse {
                    Self::Up
                } else {
                    Self::Down
                }
            }
        }
    }

    /// The [`ScrollAxis`] this direction travels along (Flutter
    /// `axisDirectionToAxis`, `painting/basic_types.dart:284-289`).
    #[must_use]
    pub const fn axis(self) -> ScrollAxis {
        match self {
            Self::Up | Self::Down => ScrollAxis::Vertical,
            Self::Right | Self::Left => ScrollAxis::Horizontal,
        }
    }

    /// Whether traveling along this direction visits physical
    /// coordinates in decreasing order (Flutter
    /// `axisDirectionIsReversed`, `painting/basic_types.dart:299-306`):
    /// [`Self::Up`] and [`Self::Left`] are reversed.
    #[must_use]
    pub const fn is_reversed(self) -> bool {
        matches!(self, Self::Up | Self::Left)
    }

    /// Whether this direction lies on `axis` (a [`ScrollAxis::Both`]
    /// view accepts every direction).
    #[must_use]
    pub const fn matches_axis(self, axis: ScrollAxis) -> bool {
        match axis {
            ScrollAxis::Both => true,
            ScrollAxis::Vertical => matches!(self, Self::Up | Self::Down),
            ScrollAxis::Horizontal => matches!(self, Self::Right | Self::Left),
        }
    }

    /// The opposite direction (Flutter `flipAxisDirection`,
    /// `painting/basic_types.dart:363-371`).
    #[must_use]
    pub const fn flip(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Right => Self::Left,
            Self::Left => Self::Right,
        }
    }

    /// `+1.0` when increasing pixels move the viewport in the
    /// positive physical axis direction (down/right:
    /// [`Self::Down`]/[`Self::Right`]), `-1.0` when they move it
    /// against it ([`Self::Up`]/[`Self::Left`]).
    #[must_use]
    pub const fn sign(self) -> f32 {
        if self.is_reversed() { -1.0 } else { 1.0 }
    }

    /// Translates a pointer-drag delta (physical travel, e.g. finger
    /// moving up is negative Y) into a pixels-space offset delta:
    /// a normal direction negates the pointer delta (dragging up
    /// scrolls forward), a reversed one passes it through (dragging
    /// down scrolls forward on an [`Self::Up`] view, dragging right
    /// on a [`Self::Left`] one) — Flutter's drag recognizer negating
    /// the pan delta into `applyUserOffset`
    /// (`widgets/scroll_position_with_single_context.dart:129-132`)
    /// after the axis direction is applied.
    #[must_use]
    pub fn offset_delta_for_pointer(self, pointer_delta: bevy::math::Vec2) -> bevy::math::Vec2 {
        -self.sign() * pointer_delta
    }

    /// Translates a wheel/pan delta already in the crate's
    /// offset-space convention (`Vec2(x, -y) * scale`, as
    /// [`super::wheel::handle_mouse_wheel_scroll_system`] builds it)
    /// into pixels space: identity on a normal direction, negated on
    /// a reversed one (the pre-WP-3 `reverse` wheel flip, F-03).
    #[must_use]
    pub fn offset_delta_for_wheel(self, wheel_delta: bevy::math::Vec2) -> bevy::math::Vec2 {
        self.sign() * wheel_delta
    }
}

/// How a scroll view combines multiple concurrent pointer drags
/// (Flutter `MultitouchDragStrategy`, `gestures/recognizer.dart:64-113`;
/// found-scroll-sliver SCROLL-05/WP-29-1).
///
/// Flutter's `ScrollBehavior` selects
/// [`Self::AverageBoundaryPointers`] on Apple platforms and
/// [`Self::LatestPointer`] elsewhere
/// (`widgets/scroll_configuration.dart:122-138`);
/// [`ScrollConfig::platform`] applies that mapping.
///
/// A plain
/// [`ScrollConfig::default`] keeps [`Self::Ignore`], the historical
/// foundation behaviour before SCROLL-05 (like the default drag-device
/// set, a documented compatibility deviation from Flutter's
/// platform defaults).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum MultitouchDragStrategy {
    /// Only the first accepted pointer drives the drag; additional
    /// pointers are ignored entirely (legacy foundation behaviour).
    #[default]
    Ignore,
    /// Only the latest accepted pointer drives the drag; when it lifts,
    /// the first accepted remaining pointer resumes
    /// (Flutter `latestPointer`).
    LatestPointer,
    /// Every accepted pointer drives the drag, combined from the
    /// boundary pointers: single-axis views report the extreme
    /// cumulative pointer movement per direction, pan (`Both`) views
    /// average all active pointers
    /// (Flutter `averageBoundaryPointers`).
    AverageBoundaryPointers,
    /// Every accepted pointer drives the drag and all pointer deltas
    /// add up (Flutter `sumAllPointers`).
    SumAllPointers,
}

/// When a user drag dismisses the soft keyboard (Flutter
/// `ScrollViewKeyboardDismissBehavior`, `widgets/scroll_configuration.dart:271-275`;
/// found-scroll-sliver WP-5/FEHL-09).
///
/// [`Self::OnDrag`] mirrors Flutter's `onDrag`: the moment a drag
/// starts scrolling the view (past the slop, on the first applied
/// update — Flutter's `ScrollUpdateNotification` with drag details,
/// `widgets/scroll_view.dart:550-560`), the foundation clears Bevy's
/// [`bevy::input_focus::InputFocus`] authority.
///
/// It deliberately never
/// touches the focus-scope authority (`FocusScopeState`): the two are
/// separate in this crate, and writing both would resurrect the
/// double-authority conflict the focus layer documents. Focus inside
/// a [`super::keyboard::KeyboardScrollExempt`] subtree (a text field
/// or slider that owns the keys) is respected and never cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum ScrollViewKeyboardDismissBehavior {
    /// Manual dismissal only (Flutter `manual`, the default): dragging
    /// a scroll view never touches keyboard focus.
    #[default]
    Manual,
    /// Dismiss the keyboard when a drag starts scrolling the view
    /// (Flutter `onDrag`).
    OnDrag,
}

/// Per-view scroll configuration component (Flutter `ScrollBehavior`,
/// `widgets/scroll_configuration.dart`).
///
/// Spawned on every [`super::view::ScrollView`]/[`super::virtual_list::VirtualListView`]
/// root (the builder's `.scroll_config(...)` wins over the defaults, and
/// the builder's explicit `physics`/`deceleration_rate`/`always_scrollable`
/// calls win over the config's).
///
/// The defaults preserve the historical
/// behaviour exactly — every device allowed (mouse drags included,
/// a documented deviation from Flutter's touch-only `dragDevices`
/// default, because mouse drag is the primary scroll input of
/// Bevy desktop/game UI), Shift as the axis-flip modifier, clamping
/// physics — so inserting this component changes nothing until a host
/// opts in.
///
/// A builder-spawned root that set neither a config nor the
/// per-field calls additionally inherits live from the nearest
/// [`super::behavior::ScrollBehaviorComponent`] ancestor, else the
/// app-wide [`super::behavior::ScrollBehaviorResource`]
/// (WP-2/SCROLL-02, WP-24-8/SCROLL-04; see that type for the
/// resolution order).
#[derive(Component, Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent per-view flags mirroring Flutter's public ScrollBehavior knobs; grouping them would break field access"
)]
pub struct ScrollConfig {
    /// Default physics policy for the view (`ScrollView.physics`).
    ///
    /// Applied at spawn unless the builder's `physics(...)` was called.
    pub physics: ScrollPhysics,
    /// Bouncing deceleration rate paired with [`Self::physics`].
    pub deceleration_rate: ScrollDecelerationRate,
    /// Explicit platform this config was built for (`None` for a plain
    /// default/host-hand-built config).
    ///
    /// [`Self::platform()`] presets stamp
    /// it; the field is carried for the platform-gated consumers (keyboard
    /// modifiers, scrollbar thumb-drag rules) and for the
    /// [`super::behavior::ScrollBehaviorResource`] inheritance of WP-2
    /// (a resource preset stamps it onto inheriting roots) — it has no
    /// effect on physics by itself: [`Self::physics`] remains the
    /// applied policy.
    pub platform: Option<ScrollPlatform>,
    /// Composable physics policy layered over [`Self::physics`]
    /// (SCROLL-01): when set, spawn and config-change sync materialize
    /// [`ScrollPhysicsPolicy::resolve_with_physics`] (against the final
    /// [`Self::physics`]) onto the view state — every override it carries
    /// (fling distance, drag-start threshold, implicit/selection-edge
    /// scrolling, always-scrollable, spring, deferred loading) wins over
    /// the corresponding plain-check defaults.
    ///
    /// `None` keeps the plain enum fast-path resolution.
    pub physics_policy: Option<ScrollPhysicsPolicy>,
    /// Pointer devices allowed to scroll this view (`dragDevices`).
    pub drag_devices: ScrollDragDevices,
    /// How concurrent pointers combine while dragging
    /// (`ScrollBehavior.getMultitouchDragStrategy`,
    /// `widgets/scroll_configuration.dart:122-138`; SCROLL-05/WP-29-1).
    ///
    /// Defaults to [`MultitouchDragStrategy::Ignore`]; the
    /// [`Self::platform`] preset stamps Flutter's platform default
    /// ([`MultitouchDragStrategy::AverageBoundaryPointers`] on iOS/macOS,
    /// [`MultitouchDragStrategy::LatestPointer`] elsewhere).
    pub multitouch_drag_strategy: MultitouchDragStrategy,
    /// Keys that flip the wheel axes for mouse-wheel input
    /// (`pointerAxisModifiers`, default Shift both sides). Phased
    /// trackpad pans never flip, exactly as in Flutter
    /// (`widgets/scrollable.dart:934-952`).
    pub pointer_axis_modifiers: Vec<KeyCode>,
    /// Reversed axis direction (Flutter `ScrollView.reverse`): wheel
    /// and drag deltas apply with flipped sign (F-03), and a
    /// single-axis view's content wrapper flips to the reverse flex
    /// direction so the content grows against the reading direction
    /// (SCROLL-04/WP-3).
    ///
    /// Automatic RTL-locale derivation is
    /// deliberately not built — there is no Directionality concept
    /// in this crate to derive it from; set
    /// [`Self::axis_direction`] explicitly for an RTL start.
    pub reverse: bool,
    /// Explicit axis direction overriding the derivation from the
    /// view's axis plus [`Self::reverse`] (SCROLL-04/WP-3; see
    /// [`AxisDirection::from_axis_and_reverse`]). `None` (the
    /// default) derives. An explicit direction whose axis does not
    /// match the view's axis is ignored (see
    /// [`Self::axis_direction_for`]).
    pub axis_direction: Option<AxisDirection>,
    /// Always drop everything up to acceptance at the drag slop
    /// (`DragStartBehavior.start`, #384), even when nothing under
    /// the pointer competes for it (#380).
    ///
    /// By default a drag whose hit→root path carries no competing
    /// pointer listener follows the finger from the first sample:
    /// Flutter's drag recognizer, alone in the arena, wins at touch
    /// down and discards nothing (`gestures/arena.dart`,
    /// `gestures/monodrag.dart`). The competition scan reads entity
    /// observers (`ObservedBy` descriptors) and known interactive
    /// components on that path, so it cannot see a *global* observer
    /// registered without an entity (`App::observe` and friends):
    /// hosts whose tap handling lives only in such a global observer
    /// should set this flag to use the contested acceptance (drop
    /// everything up to acceptance) for every drag on the view.
    /// The same applies to a
    /// host `PointerPress`/`PointerDrag` observer registered on the
    /// scroll root entity itself: root observers are exempt beside
    /// the scroll view's own drag observers, so they cannot contest
    /// a drag either (a `PointerClick` observer on the root still
    /// contests normally).
    pub always_keep_slop: bool,
    /// Pad the root with the ambient safe-area insets
    /// (`SafeAreaNode` on the root, F-14). The extent measurement reads
    /// the node's border-box size, so a host that also pins extents
    /// should account for the padding itself (wrapper recipe: put the
    /// `SafeArea` around the scroll view instead).
    pub safe_area: bool,
    /// Shrink-wrap the main axis to the content (`ShrinkWrappingViewport`,
    /// F-02): the root's main-axis size becomes `Auto`, so under a
    /// `max_height`/`max_width` constraint the view sizes to its
    /// content and scrolls only past the constraint.
    pub shrink_wrap: bool,
    /// Accept user offsets even when the content fits the viewport
    /// (Flutter's primary-scroll-view `AlwaysScrollable` default is
    /// *not* taken silently; opt in explicitly here or via the
    /// builder).
    pub always_scrollable: bool,
    /// Mouse hit-slop override in logical pixels (`None` keeps the
    /// resolved `GestureConfig` slop: 1 px precise).
    pub mouse_hit_slop_px: Option<f32>,
    /// Mouse pan-slop override (`None` keeps the resolved slop).
    pub mouse_pan_slop_px: Option<f32>,
    /// Touch hit-slop override (`None` keeps the resolved slop: the
    /// `GestureConfig` touch slop, 18 px by default).
    pub touch_hit_slop_px: Option<f32>,
    /// Touch pan-slop override (`None` keeps the resolved slop).
    pub touch_pan_slop_px: Option<f32>,
    /// Pen/unknown hit-slop override (`None` keeps the resolved slop).
    pub pen_hit_slop_px: Option<f32>,
    /// Pen/unknown pan-slop override (`None` keeps the resolved slop).
    pub pen_pan_slop_px: Option<f32>,
    /// Keyboard dismissal on drag (`ScrollView.keyboardDismissBehavior`;
    /// WP-5/FEHL-09). [`ScrollViewKeyboardDismissBehavior::Manual`] (the
    /// default) keeps drags away from keyboard focus entirely.
    pub keyboard_dismiss_behavior: ScrollViewKeyboardDismissBehavior,
}

impl Default for ScrollConfig {
    fn default() -> Self {
        Self {
            physics: ScrollPhysics::Clamping,
            deceleration_rate: ScrollDecelerationRate::Normal,
            platform: None,
            physics_policy: None,
            drag_devices: ScrollDragDevices::ALL,
            multitouch_drag_strategy: MultitouchDragStrategy::Ignore,
            pointer_axis_modifiers: vec![KeyCode::ShiftLeft, KeyCode::ShiftRight],
            reverse: false,
            axis_direction: None,
            always_keep_slop: false,
            safe_area: false,
            shrink_wrap: false,
            always_scrollable: false,
            mouse_hit_slop_px: None,
            mouse_pan_slop_px: None,
            touch_hit_slop_px: None,
            touch_pan_slop_px: None,
            pen_hit_slop_px: None,
            pen_pan_slop_px: None,
            keyboard_dismiss_behavior: ScrollViewKeyboardDismissBehavior::Manual,
        }
    }
}

impl ScrollConfig {
    /// Platform preset (`ScrollBehavior` physics, deceleration rate,
    /// and multitouch drag strategy by platform,
    /// `widgets/scroll_configuration.dart:122-138,227-257`): iOS gets
    /// bouncing/normal, macOS bouncing/fast, everything else clamping.
    /// The platform is an explicit parameter — no OS auto-detection in
    /// the foundation.
    #[must_use]
    pub fn platform(platform: ScrollPlatform) -> Self {
        let (physics, deceleration_rate) = match platform {
            ScrollPlatform::Ios => (ScrollPhysics::Bouncing, ScrollDecelerationRate::Normal),
            ScrollPlatform::MacOs => (ScrollPhysics::Bouncing, ScrollDecelerationRate::Fast),
            _ => (ScrollPhysics::Clamping, ScrollDecelerationRate::Normal),
        };
        // Flutter `ScrollBehavior.getMultitouchDragStrategy`
        // (`widgets/scroll_configuration.dart:122-138`): Apple
        // platforms use `averageBoundaryPointers`, the rest
        // `latestPointer`.
        let multitouch_drag_strategy = match platform {
            ScrollPlatform::Ios | ScrollPlatform::MacOs => {
                MultitouchDragStrategy::AverageBoundaryPointers
            }
            _ => MultitouchDragStrategy::LatestPointer,
        };
        Self {
            physics,
            deceleration_rate,
            platform: Some(platform),
            multitouch_drag_strategy,
            ..Self::default()
        }
    }

    /// The [`ScrollDragDevice`] a Bevy pointer kind maps to for
    /// [`Self::drag_devices`] filtering: mouse -> `Mouse`, touch ->
    /// `Touch`, everything else (custom/mock pointers) -> `Pen`.
    #[must_use]
    pub const fn device_for_kind(kind: GesturePointerKind) -> ScrollDragDevice {
        match kind {
            GesturePointerKind::Mouse => ScrollDragDevice::Mouse,
            GesturePointerKind::Touch => ScrollDragDevice::Touch,
            GesturePointerKind::Unknown => ScrollDragDevice::Pen,
        }
    }

    /// Returns `true` when a pointer of `kind` may drive this view.
    #[must_use]
    pub const fn allows_pointer_kind(&self, kind: GesturePointerKind) -> bool {
        self.drag_devices.contains(Self::device_for_kind(kind))
    }

    /// Returns `true` when any configured axis modifier is held
    /// (mouse-wheel axis flip, `pointerAxisModifiers`).
    #[must_use]
    pub fn axis_flip_held(&self, keys: &ButtonInput<KeyCode>) -> bool {
        self.pointer_axis_modifiers
            .iter()
            .any(|key| keys.pressed(*key))
    }

    /// Resolves the effective `(hit, pan)` slops for `kind`: start from
    /// the gesture layer's resolved values ([`crate::input::compute_slops`]
    /// against the ambient `GestureConfig`) and apply this config's
    /// per-kind overrides. Invalid overrides (non-finite or negative)
    /// are ignored, so a hand-edited config cannot wedge acceptance.
    #[must_use]
    pub fn resolve_slops(&self, kind: GesturePointerKind, hit: f32, pan: f32) -> (f32, f32) {
        let sanitise = |value: Option<f32>, fallback: f32| match value {
            Some(value) if value.is_finite() && value >= 0.0 => value,
            _ => fallback,
        };
        match kind {
            GesturePointerKind::Mouse => (
                sanitise(self.mouse_hit_slop_px, hit),
                sanitise(self.mouse_pan_slop_px, pan),
            ),
            GesturePointerKind::Touch => (
                sanitise(self.touch_hit_slop_px, hit),
                sanitise(self.touch_pan_slop_px, pan),
            ),
            GesturePointerKind::Unknown => (
                sanitise(self.pen_hit_slop_px, hit),
                sanitise(self.pen_pan_slop_px, pan),
            ),
        }
    }

    /// Restricts the allowed drag devices (`dragDevices`).
    #[must_use]
    pub const fn with_drag_devices(mut self, devices: ScrollDragDevices) -> Self {
        self.drag_devices = devices;
        self
    }

    /// Sets the multi-touch drag strategy (SCROLL-05/WP-29-1; see
    /// [`MultitouchDragStrategy`]).
    #[must_use]
    pub const fn with_multitouch_drag_strategy(mut self, strategy: MultitouchDragStrategy) -> Self {
        self.multitouch_drag_strategy = strategy;
        self
    }

    /// Sets the physics policy (`ScrollView.physics`).
    #[must_use]
    pub const fn with_physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = physics;
        self
    }

    /// Sets the explicit platform field (see [`Self::platform`]).
    #[must_use]
    pub const fn with_platform(mut self, platform: Option<ScrollPlatform>) -> Self {
        self.platform = platform;
        self
    }

    /// Sets the composable physics policy layered over [`Self::physics`]
    /// (SCROLL-01; see the field docs). The already-resolved
    /// [`Self::physics`] stays the final base physics — a policy's own
    /// `base` is folded into it only by the spawn resolution
    /// (`resolve_spawn_config`), which is also where a builder's explicit
    /// `physics(...)` call outranks the policy base.
    #[must_use]
    pub fn with_physics_policy(mut self, policy: ScrollPhysicsPolicy) -> Self {
        self.physics_policy = Some(policy);
        self
    }

    /// Resolves the effective physics values this config materializes onto
    /// a view state: the [`ScrollPhysicsPolicy`] chain flattened against
    /// the final [`Self::physics`] when a policy is set, the plain
    /// base-physics defaults otherwise.
    ///
    /// [`Self::always_scrollable`] always
    /// folds in (a policy's always-scrollable override can only add to it
    /// at this layer), so legacy configs resolve exactly as before.
    #[must_use]
    pub fn effective_physics(&self) -> EffectiveScrollPhysics {
        let mut effective = self.physics_policy.as_ref().map_or_else(
            || EffectiveScrollPhysics::from_physics(self.physics),
            |policy| policy.resolve_with_physics(self.physics),
        );
        effective.always_scrollable = effective.always_scrollable || self.always_scrollable;
        effective
    }

    /// Sets the reversed-axis flag (`ScrollView.reverse`).
    #[must_use]
    pub const fn with_reverse(mut self, reverse: bool) -> Self {
        self.reverse = reverse;
        self
    }

    /// Sets the explicit axis direction (SCROLL-04/WP-3; see the
    /// field docs). `None` restores derivation from
    /// [`Self::reverse`].
    #[must_use]
    pub const fn with_axis_direction(mut self, direction: Option<AxisDirection>) -> Self {
        self.axis_direction = direction;
        self
    }

    /// Resolves the effective [`AxisDirection`] for a view on
    /// `axis`: the explicit [`Self::axis_direction`] when set and on
    /// the view's axis, otherwise the derivation from `axis` plus
    /// [`Self::reverse`] (Flutter `ScrollView.getDirection`,
    /// `widgets/scroll_view.dart:439-440`).
    #[must_use]
    pub const fn axis_direction_for(&self, axis: ScrollAxis) -> AxisDirection {
        match self.axis_direction {
            Some(direction) if direction.matches_axis(axis) => direction,
            _ => AxisDirection::from_axis_and_reverse(axis, self.reverse),
        }
    }

    /// Sets the safe-area padding flag.
    #[must_use]
    pub const fn with_safe_area(mut self, safe_area: bool) -> Self {
        self.safe_area = safe_area;
        self
    }

    /// Sets the shrink-wrap flag.
    #[must_use]
    pub const fn with_shrink_wrap(mut self, shrink_wrap: bool) -> Self {
        self.shrink_wrap = shrink_wrap;
        self
    }

    /// Sets whether content-fitting views accept user scrolls.
    #[must_use]
    pub const fn with_always_scrollable(mut self, always_scrollable: bool) -> Self {
        self.always_scrollable = always_scrollable;
        self
    }

    /// Sets the keyboard-dismiss behavior (`ScrollView.keyboardDismissBehavior`).
    #[must_use]
    pub const fn with_keyboard_dismiss_behavior(
        mut self,
        behavior: ScrollViewKeyboardDismissBehavior,
    ) -> Self {
        self.keyboard_dismiss_behavior = behavior;
        self
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::Vec2;

    use super::AxisDirection;
    use super::MultitouchDragStrategy;
    use super::ScrollAxis;
    use super::ScrollConfig;
    use super::ScrollPlatform;

    #[test]
    fn multitouch_drag_strategy_defaults_and_platform_presets() {
        // Plain default keeps the legacy ignore behaviour; platform
        // presets stamp Flutter's `getMultitouchDragStrategy`
        // (`widgets/scroll_configuration.dart:122-138`): Apple uses
        // boundary pointers, the rest latest pointer.
        assert_eq!(
            ScrollConfig::default().multitouch_drag_strategy,
            MultitouchDragStrategy::Ignore
        );
        assert_eq!(
            ScrollConfig::platform(ScrollPlatform::Ios).multitouch_drag_strategy,
            MultitouchDragStrategy::AverageBoundaryPointers
        );
        assert_eq!(
            ScrollConfig::platform(ScrollPlatform::MacOs).multitouch_drag_strategy,
            MultitouchDragStrategy::AverageBoundaryPointers
        );
        for platform in [
            ScrollPlatform::Android,
            ScrollPlatform::Fuchsia,
            ScrollPlatform::Linux,
            ScrollPlatform::Windows,
        ] {
            assert_eq!(
                ScrollConfig::platform(platform).multitouch_drag_strategy,
                MultitouchDragStrategy::LatestPointer
            );
        }
        assert_eq!(
            ScrollConfig::default()
                .with_multitouch_drag_strategy(MultitouchDragStrategy::SumAllPointers)
                .multitouch_drag_strategy,
            MultitouchDragStrategy::SumAllPointers
        );
    }

    #[test]
    fn axis_direction_derives_from_axis_and_reverse() {
        // Flutter `getDirection` (widgets/scroll_view.dart:439-440):
        // vertical+reverse = up, horizontal+reverse = left.
        assert_eq!(
            AxisDirection::from_axis_and_reverse(ScrollAxis::Vertical, false),
            AxisDirection::Down
        );
        assert_eq!(
            AxisDirection::from_axis_and_reverse(ScrollAxis::Vertical, true),
            AxisDirection::Up
        );
        assert_eq!(
            AxisDirection::from_axis_and_reverse(ScrollAxis::Horizontal, false),
            AxisDirection::Right
        );
        assert_eq!(
            AxisDirection::from_axis_and_reverse(ScrollAxis::Horizontal, true),
            AxisDirection::Left
        );
        // Both derives the vertical direction (documented primary).
        assert_eq!(
            AxisDirection::from_axis_and_reverse(ScrollAxis::Both, true),
            AxisDirection::Up
        );
        assert!(AxisDirection::Up.is_reversed() && AxisDirection::Left.is_reversed());
        assert!(!AxisDirection::Down.is_reversed() && !AxisDirection::Right.is_reversed());
        assert_eq!(AxisDirection::Up.flip(), AxisDirection::Down);
        assert_eq!(AxisDirection::Left.axis(), ScrollAxis::Horizontal);
    }

    #[test]
    fn explicit_axis_direction_wins_only_on_its_axis() {
        let explicit = ScrollConfig::default().with_axis_direction(Some(AxisDirection::Up));
        assert_eq!(
            explicit.axis_direction_for(ScrollAxis::Vertical),
            AxisDirection::Up
        );
        // Mismatched axis: derivation (horizontal + reverse=false) wins.
        assert_eq!(
            explicit.axis_direction_for(ScrollAxis::Horizontal),
            AxisDirection::Right
        );
        // Clearing the explicit value restores derivation from `reverse`.
        let derived = explicit.with_axis_direction(None).with_reverse(true);
        assert_eq!(
            derived.axis_direction_for(ScrollAxis::Vertical),
            AxisDirection::Up
        );
        assert_eq!(
            ScrollConfig::default().axis_direction_for(ScrollAxis::Horizontal),
            AxisDirection::Right
        );
    }

    #[test]
    fn sign_helpers_translate_pointer_and_wheel_deltas() {
        // Pointer travel negates on a normal direction (drag up ->
        // forward) and passes through on a reversed one (drag down
        // -> forward on Up; drag right -> forward on Left).
        let up_travel = Vec2::new(0.0, -30.0);
        assert_eq!(
            AxisDirection::Down.offset_delta_for_pointer(up_travel),
            Vec2::new(0.0, 30.0)
        );
        assert_eq!(
            AxisDirection::Up.offset_delta_for_pointer(up_travel),
            up_travel
        );
        assert_eq!(
            AxisDirection::Left.offset_delta_for_pointer(Vec2::new(30.0, 0.0)),
            Vec2::new(30.0, 0.0)
        );
        // Wheel deltas (already offset-convention) flip only when reversed.
        let wheel = Vec2::new(0.0, -53.0);
        assert_eq!(AxisDirection::Down.offset_delta_for_wheel(wheel), wheel);
        assert_eq!(
            AxisDirection::Up.offset_delta_for_wheel(wheel),
            Vec2::new(0.0, 53.0)
        );
        assert_eq!(AxisDirection::Down.sign(), 1.0);
        assert_eq!(AxisDirection::Left.sign(), -1.0);
    }
}

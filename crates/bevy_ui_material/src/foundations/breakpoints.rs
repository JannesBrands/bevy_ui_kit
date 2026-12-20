//! Material Design 3 window size classes, safe-area insets, and viewport context.
//!
//! [`Md3ViewportContext`] is a Bevy [`Resource`] maintained from the logical
//! window size. Adaptive scaffolds read it to choose pane counts and
//! navigation patterns without querying window entities directly.

use bevy::ecs::component::Component;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::Query;
use bevy::math::Vec2;
use bevy::prelude::Entity;
use bevy::window::Window;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::core::layout::Md3EdgeInsets;

/// Display-feature types mirrored from the foundation crate
/// (`dart:ui.DisplayFeature`, WP-24-10/ADAPT-03): re-exported so Md3
/// hosts can drive [`Md3ViewportContext::display_features`] without a
/// direct foundation import.
pub use bevy_ui_foundation::{
    DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
};

/// A Material Design 3 window width class.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum Breakpoint {
    /// Width below `600 dp`.
    #[default]
    Compact,
    /// Width in `600..840 dp`.
    Medium,
    /// Width in `840..1200 dp`.
    Expanded,
    /// Width in `1200..1600 dp`.
    Large,
    /// Width of `1600 dp` or more.
    ExtraLarge,
}

impl Breakpoint {
    /// Every width class in ascending order.
    pub const ALL: [Self; 5] = [
        Self::Compact,
        Self::Medium,
        Self::Expanded,
        Self::Large,
        Self::ExtraLarge,
    ];

    /// Classifies a logical viewport width in `dp`.
    ///
    /// Corrupt widths (`NaN`, `-∞`) classify as [`Self::Compact`]: an
    /// unmeasured or corrupt viewport must degrade to the single-pane
    /// phone layout. `+∞` is a real constraint state (unbounded
    /// `maxWidth` in scrolling panes), not corruption: it passes every
    /// threshold and classifies as [`Self::ExtraLarge`], mirroring
    /// Flutter's comparisons (`∞ >= 840` selects the lateral pane in
    /// `material/about.dart`).
    #[must_use]
    pub const fn from_width(width_dp: f32) -> Self {
        if width_dp.is_nan() || width_dp < 600.0 {
            Self::Compact
        } else if width_dp < 840.0 {
            Self::Medium
        } else if width_dp < 1200.0 {
            Self::Expanded
        } else if width_dp < 1600.0 {
            Self::Large
        } else {
            Self::ExtraLarge
        }
    }

    /// Returns the lower bound of this class in `dp`.
    ///
    /// [`Self::ExtraLarge`] has no upper bound.
    #[must_use]
    pub const fn min_width_dp(self) -> f32 {
        match self {
            Self::Compact => 0.0,
            Self::Medium => 600.0,
            Self::Expanded => 840.0,
            Self::Large => 1200.0,
            Self::ExtraLarge => 1600.0,
        }
    }

    /// Recommends the number of side-by-side panes for this class.
    ///
    /// This is the single source of truth for adaptive pane counts: compact
    /// windows show one pane, medium and expanded windows show two (the
    /// list-detail and supporting-pane canonical layouts dock their second
    /// pane from medium upwards), and large and extra-large windows show
    /// three. The canonical scaffolds in `adaptive::canonical` derive their
    /// pane/column counts from here instead of restating per-class tables.
    #[must_use]
    pub const fn recommended_panes(self) -> usize {
        match self {
            Self::Compact => 1,
            Self::Medium | Self::Expanded => 2,
            Self::Large | Self::ExtraLarge => 3,
        }
    }
}

/// A Material Design 3 window height class.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum HeightBreakpoint {
    /// Height below `480 dp`.
    #[default]
    Compact,
    /// Height in `480..900 dp`.
    Medium,
    /// Height of `900 dp` or more.
    Expanded,
}

impl HeightBreakpoint {
    /// Every height class in ascending order.
    pub const ALL: [Self; 3] = [Self::Compact, Self::Medium, Self::Expanded];

    /// Classifies a logical viewport height in `dp`.
    ///
    /// Corrupt heights (`NaN`, `-∞`) classify as [`Self::Compact`];
    /// `+∞` passes every threshold and classifies as
    /// [`Self::Expanded`], mirroring [`Breakpoint::from_width`].
    #[must_use]
    pub const fn from_height(height_dp: f32) -> Self {
        if height_dp.is_nan() || height_dp < 480.0 {
            Self::Compact
        } else if height_dp < 900.0 {
            Self::Medium
        } else {
            Self::Expanded
        }
    }

    /// Returns the lower bound of this class in `dp`.
    ///
    /// [`Self::Expanded`] has no upper bound.
    #[must_use]
    pub const fn min_height_dp(self) -> f32 {
        match self {
            Self::Compact => 0.0,
            Self::Medium => 480.0,
            Self::Expanded => 900.0,
        }
    }
}

/// Viewport orientation derived from the logical window size.
///
/// Mirrors Flutter's `Orientation` (`widgets/media_query.dart`): landscape
/// iff `width > height`; a square viewport is portrait.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum ViewportOrientation {
    /// Height dominates (square counts as portrait, like Flutter).
    #[default]
    Portrait,
    /// Width strictly dominates height.
    Landscape,
}

impl ViewportOrientation {
    /// Every orientation in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Portrait, Self::Landscape];

    /// Classifies a logical size: landscape iff `width > height`.
    #[must_use]
    pub const fn from_dimensions(width_dp: f32, height_dp: f32) -> Self {
        if width_dp > height_dp {
            Self::Landscape
        } else {
            Self::Portrait
        }
    }

    /// Returns `true` for [`Self::Portrait`].
    #[must_use]
    pub const fn is_portrait(self) -> bool {
        matches!(self, Self::Portrait)
    }

    /// Returns `true` for [`Self::Landscape`].
    #[must_use]
    pub const fn is_landscape(self) -> bool {
        matches!(self, Self::Landscape)
    }
}

/// Window insets that keep content clear of notches, system bars, and cutouts.
///
/// Type alias of the foundation crate's
/// [`bevy_ui_foundation::SafeAreaInsets`] (WP-10): the foundation
/// resource is the single source of truth for platform-obstructed
/// regions, and [`Md3ViewportContext`] mirrors that one type instead
/// of maintaining a duplicate struct with its own sanitisation and
/// `From` conversions. Constructors (`new`, `uniform`/`all`,
/// `sanitized`) and edge sums (`horizontal`/`vertical`, `is_zero`)
/// are the foundation type's. Directional resolution deliberately
/// does *not* live here — these are physical insets; use
/// [`Md3EdgeInsets::resolve`] on consumer padding instead.
pub type SafeAreaInsets = bevy_ui_foundation::SafeAreaInsets;

impl From<Md3EdgeInsets> for SafeAreaInsets {
    fn from(insets: Md3EdgeInsets) -> Self {
        Self::new(insets.top, insets.right, insets.bottom, insets.left)
    }
}

impl From<SafeAreaInsets> for Md3EdgeInsets {
    fn from(insets: SafeAreaInsets) -> Self {
        Self::new(insets.top, insets.right, insets.bottom, insets.left)
    }
}

/// Collapses a non-finite or negative inset edge to `0.0`.
const fn sanitize_inset(inset_dp: f32) -> f32 {
    if inset_dp.is_finite() && inset_dp > 0.0 {
        inset_dp
    } else {
        0.0
    }
}

/// The current logical viewport and its derived Material Design 3 classes.
///
/// The resource is updated by the core plugin's viewport sync system
/// whenever the primary window's logical size changes; widgets and adaptive
/// scaffolds read it instead of tracking window entities. A
/// pane/split-screen ancestor can host its own context for its subtree
/// via [`Md3ViewportContextComponent`] (see
/// [`nearest_viewport_context`]); the resource stays the fallback.
/// Hosts may still
/// override the resource directly (for example to drive adaptive layouts
/// from a split-screen pane): the sync system only writes when the window
/// size actually changed, and host systems ordered after it in `Update`
/// see the final value. The foundation `MediaQueryData` resource is the
/// cross-crate viewport truth (WP-6): `sync_md3_media_query_projection_system`
/// projects size, pixel ratio, display features, and the inset groups
/// bidirectionally onto this context (its `safe_area` mirror stays
/// owned by the viewport sync above) and feeds the media query's
/// platform brightness from `Md3Theme::system_is_dark`. Navigation and
/// sheet surfaces consume
/// [`Self::safe_area`] through
/// [`Md3SafeAreaPolicy`](super::safe_area_sync::Md3SafeAreaPolicy),
/// whose sync runs directly after the viewport sync, so a host
/// override written in a system ordered after the core chain takes
/// effect on the following frame.
#[derive(Resource, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub struct Md3ViewportContext {
    /// Logical width in `dp`.
    pub width_dp: f32,
    /// Logical height in `dp`.
    pub height_dp: f32,
    /// Device pixel ratio (Flutter's `MediaQuery.devicePixelRatio`).
    ///
    /// The *single* stored pixel-ratio field (WP-10): Bevy's
    /// `Window::scale_factor()` mirrors here, sanitised on write
    /// (finite and `> 0.0`, otherwise `1.0`) by
    /// [`Self::with_device_pixel_ratio`] / [`Self::with_scale_factor`].
    /// [`Self::scale_factor()`] is a computed getter over this field,
    /// so a direct field write can never desynchronise a second copy
    /// (the old duplicate public `scale_factor` field was a silent
    /// no-op trap: syncs read only this field). Deserialises to `1.0`
    /// for payloads written before the field existed; legacy payloads
    /// that still carry the derived `width_breakpoint` /
    /// `height_breakpoint` / `orientation` / `scale_factor` entries
    /// have them ignored on load — the classes and orientation are
    /// recomputed from `width_dp`/`height_dp` and the pixel ratio
    /// from this field.
    #[cfg_attr(feature = "serde", serde(default = "default_scale_factor"))]
    pub device_pixel_ratio: f32,
    /// Derived usable padding (Flutter's `MediaQuery.padding`):
    /// `max(0, view_padding - view_insets)` per edge once a basis is
    /// driven, mirroring the foundation [`bevy_ui_foundation::SafeAreaInsets`]
    /// resource. This field is an *output* of the viewport sync, not a
    /// basis: the full platform padding lives in [`Self::view_padding`]
    /// (mirrored to the foundation `ViewPaddingInsets` resource), so a
    /// direct write here is only honoured as a legacy basis while no
    /// basis was established yet or no view insets are driven (see
    /// `sync_md3_viewport_context_system`).
    pub safe_area: SafeAreaInsets,
    /// Insets occupied by transient system UI such as the software
    /// keyboard (Flutter's `MediaQuery.viewInsets`).
    ///
    /// Bevy/Winit provides no reliable keyboard insets on desktop, so the
    /// host sets this field (directly or through
    /// [`Self::with_view_insets`]); scaffolds honour it only when
    /// `resize_to_avoid_bottom_inset` is set, mirroring Flutter's
    /// `Scaffold.resizeToAvoidBottomInset`
    /// (`material/scaffold.dart:2776-2778,3217-3219`). Deserialises to zero
    /// for payloads written before the field existed.
    #[cfg_attr(feature = "serde", serde(default))]
    pub view_insets: SafeAreaInsets,
    /// Full platform insets before transient UI shrank them (Flutter's
    /// `MediaQuery.viewPadding`).
    ///
    /// Host-set like [`Self::view_insets`] (Bevy exposes no OS source on
    /// desktop). This field is the derivation basis: [`Self::padding`]
    /// subtracts [`Self::view_insets`] from it per edge, falling back
    /// per edge to [`Self::safe_area`] on every edge this field leaves
    /// at zero, which keeps the legacy foundation-as-source hosts
    /// working (a host that drives only `view_insets` — the keyboard —
    /// shrinks the legacy basis instead of padding against an all-zero
    /// basis, and a partially driven basis keeps the undriven edges'
    /// safe-area insets instead of losing the notch). Deserialises to
    /// zero for older payloads.
    #[cfg_attr(feature = "serde", serde(default))]
    pub view_padding: SafeAreaInsets,
    /// Insets reserved for system gestures (Flutter's
    /// `MediaQuery.systemGestureInsets`).
    ///
    /// Host-set data only: no M3 scaffold consumes gesture insets on
    /// desktop Bevy, so the field is carried for hosts that need to
    /// round-trip the full `MediaQuery` inset set. Deserialises to zero
    /// for older payloads.
    #[cfg_attr(feature = "serde", serde(default))]
    pub system_gesture_insets: SafeAreaInsets,
    /// Display features in view coordinates (Flutter's
    /// `MediaQuery.displayFeatures`, `media_query.dart:239,361`; the
    /// `dart:ui.DisplayFeature` model —
    /// hinge/fold/cutout bounds plus posture state).
    ///
    /// Host-fed like [`Self::view_insets`]: Bevy/winit reports no
    /// foldable features on desktop, so the host sets this field
    /// (directly or through [`Self::with_display_features`]) or drives
    /// the foundation `MediaQueryData::display_features` mirror, and
    /// the WP-6 projection keeps both sides coherent (ADAPT-03).
    /// Carrying the list drops the former `Copy` impl: contexts are
    /// now cloned where a copy was previously taken. Window-level
    /// adaptive resolution classifies the *raw* window size
    /// ([`Self::width_breakpoint`], Flutter's `MediaQuery.size`;
    /// ADAPT-07); the usable sub-screen/safe helpers
    /// ([`Self::usable_width_dp`] /
    /// [`Self::effective_width_breakpoint`]) remain explicit
    /// opt-ins for hosts that resolve against a folded sub-screen,
    /// while pane-local constraints/measured boxes already carry the
    /// sub-screen extent.
    /// Deserialises to empty for payloads written before the field
    /// existed.
    #[cfg_attr(feature = "serde", serde(default))]
    pub display_features: Vec<DisplayFeature>,
}

impl Default for Md3ViewportContext {
    /// Compact `0 x 0` portrait context at pixel ratio `1.0`, no insets.
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}

/// The per-entity component form of [`Md3ViewportContext`]: a
/// pane/split-screen ancestor hosts it to shadow the window-wide
/// resource for its subtree (see [`nearest_viewport_context`]).
///
/// The wrapper exists because Bevy 0.20 enforces singletons for
/// `derive(Resource)` types: inserting a second `Md3ViewportContext`
/// next to the resource singleton is removed by the resource hook, so
/// per-entity contexts must be a distinct type (the foundation's
/// `MediaQueryDataComponent` is the same pattern).
/// [`nearest_viewport_context`] unwraps this component, so consumers
/// read plain [`Md3ViewportContext`] values either way.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3ViewportContextComponent(pub Md3ViewportContext);

impl Md3ViewportContextComponent {
    /// Creates the component form of `context`.
    #[must_use]
    pub const fn new(context: Md3ViewportContext) -> Self {
        Self(context)
    }

    /// Returns the inner viewport context.
    #[must_use]
    pub fn into_inner(self) -> Md3ViewportContext {
        self.0
    }
}

/// Marks the [`Md3ViewportContextComponent`] on the same entity as
/// auto-derived from a measured pane size (WP-19-1/ADAPT-01,
/// classified in WP-25-1/ADAPT-23).
///
/// The adaptive pane sync derives that component from the pane's
/// measured `ComputedNode` box for *classification* (width/height
/// classes), deliberately with zero insets: the measured box is
/// already deflated by ancestor padding, so window insets must not
/// be subtracted a second time. That makes the component a pane-size
/// host, but not an inset host — in Flutter a `LayoutBuilder` pane
/// leaves `MediaQuery.padding` untouched for its subtree
/// (`media_query.dart:1902-1903`), so inset consumers such as the
/// safe-area fold must skip a marked context and keep walking to the
/// next host (window media query / viewport resource). Manually
/// inserted pane contexts carry no marker and keep hosting their
/// insets for the subtree.
///
/// The marker snapshots the derived context it last wrote, so the
/// pane sync can tell its own write apart from a host-supplied
/// manual replacement (which wins and clears the marker).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3AutoPaneViewportContext {
    derived: Md3ViewportContext,
}

impl Md3AutoPaneViewportContext {
    /// Creates the marker for an auto-derived context of
    /// `derived` (the value the pane sync just published).
    #[must_use]
    pub const fn new(derived: Md3ViewportContext) -> Self {
        Self { derived }
    }

    /// Returns the auto-derived context snapshot last published by
    /// the pane sync.
    #[must_use]
    pub const fn derived(&self) -> &Md3ViewportContext {
        &self.derived
    }
}

impl Md3ViewportContext {
    /// Creates a context from a logical size with zero safe-area insets.
    #[must_use]
    pub const fn new(width_dp: f32, height_dp: f32) -> Self {
        Self {
            width_dp: sanitize_dimension(width_dp),
            height_dp: sanitize_dimension(height_dp),
            device_pixel_ratio: 1.0,
            safe_area: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            view_insets: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            view_padding: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            system_gesture_insets: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            display_features: Vec::new(),
        }
    }

    /// Creates a context from a Bevy [`Window`]'s logical size and scale
    /// factor (Flutter's `MediaQuery.fromWindow`, `media_query.dart`).
    #[must_use]
    pub fn from_window(window: &Window) -> Self {
        Self::new(window.width(), window.height()).with_device_pixel_ratio(window.scale_factor())
    }

    /// Stores a new logical size; the size classes and orientation
    /// are recomputed on read by [`Self::width_breakpoint()`],
    /// [`Self::height_breakpoint()`], and [`Self::orientation()`], so
    /// they can never go stale against these dimensions (WP-10).
    ///
    /// Non-finite dimensions are stored as `0.0` (compact classes) so a
    /// corrupt window report can never poison the derived classes or the
    /// safe-area arithmetic. Safe-area and view insets are retained; update
    /// them separately when the host reports new insets.
    pub const fn update_from_size(&mut self, width_dp: f32, height_dp: f32) {
        self.width_dp = sanitize_dimension(width_dp);
        self.height_dp = sanitize_dimension(height_dp);
    }

    /// Returns the width class derived from the current
    /// [`Self::width_dp`] (the raw window class, before insets, and
    /// the class adaptive window resolution reads; ADAPT-07). See
    /// [`Self::effective_width_breakpoint()`] for the explicit
    /// usable sub-screen/safe helper.
    ///
    /// Computed on every read since WP-10: a direct write to
    /// `width_dp` is reflected immediately instead of leaving a stored
    /// class stale.
    #[must_use]
    pub const fn width_breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.width_dp)
    }

    /// Returns the height class derived from the current
    /// [`Self::height_dp`], computed on every read (see
    /// [`Self::width_breakpoint()`]).
    #[must_use]
    pub const fn height_breakpoint(&self) -> HeightBreakpoint {
        HeightBreakpoint::from_height(self.height_dp)
    }

    /// Returns the orientation derived from the current logical size
    /// (`width > height`, square is portrait — Flutter's
    /// `MediaQuery.orientation`, `media_query.dart:913-915`), computed
    /// on every read (see [`Self::width_breakpoint()`]).
    #[must_use]
    pub const fn orientation(&self) -> ViewportOrientation {
        ViewportOrientation::from_dimensions(self.width_dp, self.height_dp)
    }

    /// Returns `true` when the viewport is portrait (square included).
    #[must_use]
    pub const fn is_portrait(&self) -> bool {
        self.orientation().is_portrait()
    }

    /// Returns `true` when the viewport is landscape.
    #[must_use]
    pub const fn is_landscape(&self) -> bool {
        self.orientation().is_landscape()
    }

    /// Returns the window scale factor (Bevy's
    /// `Window::scale_factor()`), computed from the single stored
    /// [`Self::device_pixel_ratio`] field (WP-10).
    ///
    /// Sanitised like [`Self::effective_device_pixel_ratio()`], so a
    /// direct write to either name's former field can no longer be
    /// silently ignored.
    #[must_use]
    pub const fn scale_factor(&self) -> f32 {
        self.effective_device_pixel_ratio()
    }

    /// Returns the sanitised device pixel ratio, repairing direct field
    /// writes (non-finite or `<= 0.0` collapses to `1.0`).
    #[must_use]
    pub const fn effective_device_pixel_ratio(&self) -> f32 {
        sanitize_scale_factor(self.device_pixel_ratio)
    }

    /// Sets the stored device pixel ratio, sanitising the value
    /// (finite and `> 0.0`, otherwise `1.0`).
    /// [`Self::scale_factor()`] reads the same field, so one setter
    /// keeps both names in step by construction.
    pub const fn set_device_pixel_ratio(&mut self, device_pixel_ratio: f32) {
        self.device_pixel_ratio = sanitize_scale_factor(device_pixel_ratio);
    }

    /// Returns a context with the given device pixel ratio.
    #[must_use]
    pub const fn with_device_pixel_ratio(mut self, device_pixel_ratio: f32) -> Self {
        self.set_device_pixel_ratio(device_pixel_ratio);
        self
    }

    /// Sets the stored pixel ratio from a window scale factor; see
    /// [`Self::set_device_pixel_ratio`].
    pub const fn set_scale_factor(&mut self, scale_factor: f32) {
        self.set_device_pixel_ratio(scale_factor);
    }

    /// Returns a context with the given window scale factor; see
    /// [`Self::with_device_pixel_ratio`].
    #[must_use]
    pub const fn with_scale_factor(mut self, scale_factor: f32) -> Self {
        self.set_scale_factor(scale_factor);
        self
    }

    /// Explicit helper classifying the *usable* width instead of the
    /// raw window width: the width of the sub-screen closest to the
    /// origin (Flutter's LTR fallback anchor,
    /// `display_feature_sub_screen.dart:121-126`) after horizontal
    /// safe-area insets — i.e. [`Self::usable_width_dp`].
    ///
    /// Window-level adaptive resolution (`crate::adaptive`)
    /// classifies the raw window size ([`Self::width_breakpoint`],
    /// Flutter's full `MediaQuery.size`; ADAPT-07) and pane-local
    /// resolution reads the pane's incoming constraints — which are
    /// already deflated by ancestor padding/sub-screen layout, with
    /// no second inset subtraction. This helper stays available for
    /// hosts that explicitly resolve against the origin sub-screen:
    /// a `1600 dp` unfolded window with a `790..810` hinge reports
    /// `790 dp` (minus insets), i.e. medium instead of extra-large,
    /// and with no display features the usable width is exactly
    /// [`Self::safe_width_dp`].
    #[must_use]
    pub const fn effective_width_breakpoint(&self) -> Breakpoint {
        Breakpoint::from_width(self.usable_width_dp())
    }

    /// Explicit helper classifying the *usable* height instead of the
    /// raw window height: the height of the origin sub-screen after
    /// vertical safe-area insets — i.e. [`Self::usable_height_dp`].
    ///
    /// Symmetric to [`Self::effective_width_breakpoint`]; the
    /// navigation compact-height gate stays on the raw
    /// [`Self::height_breakpoint`] as a documented Md3 extension
    /// (ADAPT-07), mirroring the raw window width class, so width and
    /// height classification are never asymmetrically deflated.
    #[must_use]
    pub const fn effective_height_breakpoint(&self) -> HeightBreakpoint {
        HeightBreakpoint::from_height(self.usable_height_dp())
    }

    /// Returns a context with the given safe-area insets, clamped to
    /// `>= 0.0` per edge so direct field writes used to build the value
    /// cannot widen the safe size.
    #[must_use]
    pub const fn with_safe_area(mut self, safe_area: SafeAreaInsets) -> Self {
        self.safe_area = SafeAreaInsets::new(
            safe_area.top,
            safe_area.right,
            safe_area.bottom,
            safe_area.left,
        );
        // Keep the derivation coherent: a host-set safe area is the
        // current padding, so it is also the view padding baseline the
        // derived `padding()` subtracts view insets from.
        self.view_padding = self.safe_area;
        self
    }

    /// Returns a context with the given view insets.
    ///
    /// This is the host-set keyboard/system-UI inset field (Flutter's
    /// `MediaQuery.viewInsets`, `media_query.dart`): Bevy does not report
    /// it on desktop, so hosts on mobile-style platforms write it here and
    /// scaffolds with `resize_to_avoid_bottom_inset` shrink their body by
    /// `view_insets.bottom`.
    #[must_use]
    pub const fn with_view_insets(mut self, view_insets: SafeAreaInsets) -> Self {
        self.view_insets = SafeAreaInsets::new(
            view_insets.top,
            view_insets.right,
            view_insets.bottom,
            view_insets.left,
        );
        self
    }

    /// Returns a context with the given full view padding (Flutter's
    /// `MediaQuery.viewPadding`).
    ///
    /// [`Self::safe_area`] is deliberately not rewritten here: the
    /// viewport sync re-derives it from this basis (and mirrors the
    /// basis to the foundation `ViewPaddingInsets` resource), while
    /// [`Self::padding`] derives the keyboard-shrunk value on read.
    #[must_use]
    pub const fn with_view_padding(mut self, view_padding: SafeAreaInsets) -> Self {
        self.view_padding = SafeAreaInsets::new(
            view_padding.top,
            view_padding.right,
            view_padding.bottom,
            view_padding.left,
        );
        self
    }

    /// Returns a context with the given system gesture insets
    /// (host-set data, see [`Self::system_gesture_insets`]).
    #[must_use]
    pub const fn with_system_gesture_insets(
        mut self,
        system_gesture_insets: SafeAreaInsets,
    ) -> Self {
        self.system_gesture_insets = SafeAreaInsets::new(
            system_gesture_insets.top,
            system_gesture_insets.right,
            system_gesture_insets.bottom,
            system_gesture_insets.left,
        );
        self
    }

    /// Returns a context with the given display features (host-fed
    /// foldable/cutout data, see [`Self::display_features`]),
    /// sanitised per feature so corrupt bounds or a cutout posture
    /// cannot poison the sub-screen arithmetic.
    #[must_use]
    pub fn with_display_features(mut self, display_features: Vec<DisplayFeature>) -> Self {
        self.display_features = display_features
            .into_iter()
            .map(DisplayFeature::sanitized)
            .collect();
        self
    }

    /// Returns the usable padding (Flutter's `MediaQuery.padding`):
    /// `max(0, basis - view_insets)` per edge, where the basis is
    /// [`Self::view_padding_basis`] (per-edge fallback, see there).
    ///
    /// The fallback is what keeps a host that drives only
    /// [`Self::view_insets`] (the keyboard) correct: the keyboard shrinks
    /// the legacy safe-area basis instead of deriving against an
    /// all-zero `view_padding`, and closing the keyboard restores the
    /// full padding because the basis is never rewritten with the shrunk
    /// value. While neither field is driven the derivation degenerates
    /// to the mirrored [`Self::safe_area`] unchanged, so legacy
    /// foundation-as-source hosts keep working.
    #[must_use]
    pub const fn padding(&self) -> SafeAreaInsets {
        self.derived_padding(self.view_padding_basis())
    }

    /// Returns the full platform padding basis (Flutter's
    /// `MediaQuery.viewPadding`, `media_query.dart:331-333,575-585`):
    /// [`Self::view_padding`] per edge once that edge is driven
    /// (nonzero), otherwise [`Self::safe_area`] for that edge as the
    /// legacy basis. This is the value [`Self::padding`] subtracts
    /// [`Self::view_insets`] from; scaffold geometry reads it directly
    /// for the `minViewPadding` half of Flutter's inset split
    /// (`material/scaffold.dart:3223-3225`).
    ///
    /// The fallback is per edge, not all-or-nothing: a host that drives
    /// only some edges of `view_padding` (say the top notch) keeps the
    /// remaining edges' safe-area insets instead of deriving them
    /// against zero and losing them. Fully synced contexts are
    /// unaffected: there `safe_area` is the derived
    /// `max(0, view_padding - view_insets)`, so an undriven edge's
    /// fallback contributes `0` exactly like the driven basis would.
    #[must_use]
    pub const fn view_padding_basis(&self) -> SafeAreaInsets {
        SafeAreaInsets::new(
            if self.view_padding.top == 0.0 {
                self.safe_area.top
            } else {
                self.view_padding.top
            },
            if self.view_padding.right == 0.0 {
                self.safe_area.right
            } else {
                self.view_padding.right
            },
            if self.view_padding.bottom == 0.0 {
                self.safe_area.bottom
            } else {
                self.view_padding.bottom
            },
            if self.view_padding.left == 0.0 {
                self.safe_area.left
            } else {
                self.view_padding.left
            },
        )
    }

    /// The raw Flutter derivation behind [`Self::padding`]:
    /// `max(0, basis - view_insets)` per edge, sanitised.
    const fn derived_padding(&self, basis: SafeAreaInsets) -> SafeAreaInsets {
        SafeAreaInsets::new(
            (sanitize_inset(basis.top) - sanitize_inset(self.view_insets.top)).max(0.0),
            (sanitize_inset(basis.right) - sanitize_inset(self.view_insets.right)).max(0.0),
            (sanitize_inset(basis.bottom) - sanitize_inset(self.view_insets.bottom)).max(0.0),
            (sanitize_inset(basis.left) - sanitize_inset(self.view_insets.left)).max(0.0),
        )
    }

    /// Returns the width available after subtracting horizontal insets.
    ///
    /// Clamped to `>= 0.0`: oversized insets report zero available width
    /// instead of a negative extent.
    #[must_use]
    pub const fn safe_width_dp(&self) -> f32 {
        (self.width_dp - self.safe_area.horizontal()).max(0.0)
    }

    /// Returns the height available after subtracting vertical insets.
    ///
    /// Clamped to `>= 0.0`, like [`Self::safe_width_dp`]. Insets only:
    /// display features are accounted by [`Self::usable_height_dp`].
    #[must_use]
    pub const fn safe_height_dp(&self) -> f32 {
        (self.height_dp - self.safe_area.vertical()).max(0.0)
    }

    /// Returns the width usable for content on one sub-screen: the
    /// width of the origin sub-screen (the sub-screen closest to
    /// `(0, 0)` — Flutter's LTR `DisplayFeatureSubScreen` fallback,
    /// `display_feature_sub_screen.dart:121-126`) minus horizontal
    /// safe-area insets, clamped to `>= 0.0`.
    ///
    /// A vertical hinge splitting a `1600 dp` unfolded window at
    /// `790..810` therefore reports `790 dp` (minus insets), not the
    /// `1600 dp` window width (ADAPT-03); a horizontal hinge leaves
    /// the width untouched. With no obstructing features the result
    /// is exactly [`Self::safe_width_dp`]. The origin sub-screen is
    /// computed allocation-free in `top_left_sub_screen`, which is
    /// the foundation `closest_sub_screen` at the origin anchor for
    /// every in-view feature set (asserted against the foundation
    /// arithmetic in the tests); hosts anchored elsewhere use
    /// [`Self::closest_sub_screen`].
    #[must_use]
    pub const fn usable_width_dp(&self) -> f32 {
        let sub_screen = top_left_sub_screen(
            self.width_dp,
            self.height_dp,
            self.display_features.as_slice(),
        );
        (sub_screen.width() - self.safe_area.horizontal()).max(0.0)
    }

    /// Returns the height usable for content on one sub-screen: the
    /// origin sub-screen height minus vertical safe-area insets,
    /// clamped to `>= 0.0`. Symmetric to [`Self::usable_width_dp`];
    /// a horizontal half-opened fold splits the height the same way
    /// a vertical hinge splits the width.
    #[must_use]
    pub const fn usable_height_dp(&self) -> f32 {
        let sub_screen = top_left_sub_screen(
            self.width_dp,
            self.height_dp,
            self.display_features.as_slice(),
        );
        (sub_screen.height() - self.safe_area.vertical()).max(0.0)
    }

    /// Returns the sub-screen closest to `anchor` for this context's
    /// size and display features, delegating to the foundation
    /// arithmetic (Flutter's `subScreensInBounds` +
    /// `_closestToAnchorPoint` +
    /// `_capOffset`, `display_feature_sub_screen.dart:103-108,141-257`):
    /// the anchor is capped into the window size first, so an
    /// infinite anchor selects the bottom-right sub-screen. A context
    /// without splitting features returns the full window bounds.
    #[must_use]
    pub fn closest_sub_screen(&self, anchor: Vec2) -> DisplayRect {
        let size = Vec2::new(
            sanitize_dimension(self.width_dp),
            sanitize_dimension(self.height_dp),
        );
        let wanted = DisplayRect::new(0.0, 0.0, size.x, size.y);
        let anchor = bevy_ui_foundation::cap_anchor_point(anchor, size);
        let sub_screens = bevy_ui_foundation::sub_screens_in_bounds(
            wanted,
            &bevy_ui_foundation::avoid_bounds(&self.display_features),
        );
        bevy_ui_foundation::closest_sub_screen(&sub_screens, anchor).unwrap_or(wanted)
    }
}

/// The sub-screen containing the origin after splitting the window
/// along every obstructing display feature, computed without
/// allocation (the `const` counterpart of the foundation
/// `sub_screens_in_bounds` + `closest_sub_screen` at anchor
/// `(0, 0)`, Flutter's LTR fallback).
///
/// Sequentially keeps only the piece nearest the origin: a feature
/// covering the current piece's full height splits it left/right
/// and the left piece wins when one exists (otherwise the right
/// piece, e.g. a hinge touching the left edge); a feature covering
/// the full width splits it top/bottom likewise. Non-splitting
/// features leave the piece untouched, exactly like Flutter's
/// `subScreensInBounds` (`display_feature_sub_screen.dart:198-243`).
/// A feature covering the whole piece (degenerate) leaves it
/// unchanged instead of vanishing, mirroring the foundation
/// closest-screen fallback to the full bounds. Split edges are
/// clamped into the current piece so out-of-view host bounds can
/// never widen the result past the window.
const fn top_left_sub_screen(
    width_dp: f32,
    height_dp: f32,
    display_features: &[DisplayFeature],
) -> DisplayRect {
    let mut screen = DisplayRect::new(0.0, 0.0, width_dp, height_dp);
    let mut index = 0;
    while index < display_features.len() {
        let feature = display_features[index].sanitized();
        index += 1;
        if !feature.obstructs() {
            continue;
        }
        let bounds = feature.bounds.sanitized();
        if screen.top >= bounds.top && screen.bottom <= bounds.bottom {
            // Vertical split: the left piece is nearest the origin.
            if screen.left < bounds.left {
                screen.right = bounds.left.min(screen.right);
            } else if screen.right > bounds.right {
                screen.left = bounds.right.max(screen.left);
            }
        } else if screen.left >= bounds.left && screen.right <= bounds.right {
            // Horizontal split: the top piece is nearest the origin.
            if screen.top < bounds.top {
                screen.bottom = bounds.top.min(screen.bottom);
            } else if screen.bottom > bounds.bottom {
                screen.top = bounds.bottom.max(screen.top);
            }
        }
    }
    screen.sanitized()
}

/// Collapses a non-finite or negative viewport dimension to `0.0`.
pub(crate) const fn sanitize_dimension(dimension_dp: f32) -> f32 {
    if dimension_dp.is_finite() {
        dimension_dp.max(0.0)
    } else {
        0.0
    }
}

/// Collapses a non-finite or non-positive pixel ratio to `1.0`.
const fn sanitize_scale_factor(scale_factor: f32) -> f32 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

/// Serde default for the pixel-ratio fields on pre-existing payloads.
#[cfg(feature = "serde")]
const fn default_scale_factor() -> f32 {
    1.0
}

/// Maximum number of ancestors [`nearest_viewport_context`] walks.
pub const MAX_VIEWPORT_CONTEXT_DEPTH: usize = 64;

/// Finds the nearest per-entity [`Md3ViewportContext`] for `entity`.
///
/// The walk starts at the entity itself and follows [`ChildOf`] upwards
/// for at most [`MAX_VIEWPORT_CONTEXT_DEPTH`] links, mirroring
/// `nearest_theme_context`; `None` means no ancestor (including the
/// entity) carries a [`Md3ViewportContextComponent`], so callers fall
/// back to the [`Md3ViewportContext`] resource. This is the
/// pane/split-screen path: a pane ancestor hosting its own context
/// shadows the window-wide one.
#[must_use]
pub fn nearest_viewport_context(
    entity: Entity,
    contexts: &Query<&Md3ViewportContextComponent>,
    parents: &Query<&ChildOf>,
) -> Option<Md3ViewportContext> {
    let mut current = Some(entity);
    for _ in 0..=MAX_VIEWPORT_CONTEXT_DEPTH {
        let node = current?;
        if let Ok(context) = contexts.get(node) {
            return Some(context.0.clone());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        Breakpoint, HeightBreakpoint, Md3ViewportContext, SafeAreaInsets, ViewportOrientation,
        nearest_viewport_context,
    };
    use bevy::ecs::hierarchy::ChildOf;

    #[test]
    fn width_classes_match_m3_boundaries() {
        assert_eq!(Breakpoint::from_width(0.0), Breakpoint::Compact);
        assert_eq!(Breakpoint::from_width(599.9), Breakpoint::Compact);
        assert_eq!(Breakpoint::from_width(600.0), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(839.9), Breakpoint::Medium);
        assert_eq!(Breakpoint::from_width(840.0), Breakpoint::Expanded);
        assert_eq!(Breakpoint::from_width(1199.9), Breakpoint::Expanded);
        assert_eq!(Breakpoint::from_width(1200.0), Breakpoint::Large);
        assert_eq!(Breakpoint::from_width(1599.9), Breakpoint::Large);
        assert_eq!(Breakpoint::from_width(1600.0), Breakpoint::ExtraLarge);
    }

    #[test]
    fn height_classes_match_m3_boundaries() {
        assert_eq!(
            HeightBreakpoint::from_height(479.9),
            HeightBreakpoint::Compact
        );
        assert_eq!(
            HeightBreakpoint::from_height(480.0),
            HeightBreakpoint::Medium
        );
        assert_eq!(
            HeightBreakpoint::from_height(899.9),
            HeightBreakpoint::Medium
        );
        assert_eq!(
            HeightBreakpoint::from_height(900.0),
            HeightBreakpoint::Expanded
        );
    }

    #[test]
    fn recommended_panes_grow_with_the_window() {
        assert_eq!(Breakpoint::Compact.recommended_panes(), 1);
        assert_eq!(Breakpoint::Medium.recommended_panes(), 2);
        assert_eq!(Breakpoint::Expanded.recommended_panes(), 2);
        assert_eq!(Breakpoint::Large.recommended_panes(), 3);
        assert_eq!(Breakpoint::ExtraLarge.recommended_panes(), 3);
    }

    #[test]
    fn non_finite_dimensions_classify_as_compact_and_safe_sizes_clamp() {
        // Corrupt values degrade to compact; `+∞` is an unbounded
        // constraint (Flutter `about.dart:1385-1388`: `∞ >= 840`
        // selects the lateral pane), so it passes every threshold
        // (ADAPT-15).
        assert_eq!(Breakpoint::from_width(f32::NAN), Breakpoint::Compact);
        assert_eq!(
            Breakpoint::from_width(f32::INFINITY),
            Breakpoint::ExtraLarge
        );
        assert_eq!(
            Breakpoint::from_width(f32::NEG_INFINITY),
            Breakpoint::Compact
        );
        assert_eq!(
            HeightBreakpoint::from_height(f32::NAN),
            HeightBreakpoint::Compact
        );
        assert_eq!(
            HeightBreakpoint::from_height(f32::INFINITY),
            HeightBreakpoint::Expanded
        );
        assert_eq!(
            HeightBreakpoint::from_height(f32::NEG_INFINITY),
            HeightBreakpoint::Compact
        );

        let mut context =
            Md3ViewportContext::new(100.0, 50.0).with_safe_area(SafeAreaInsets::uniform(80.0));
        assert_eq!(context.safe_width_dp(), 0.0);
        assert_eq!(context.safe_height_dp(), 0.0);

        // Stored dimensions are sanitised on write, so a corrupt
        // report still reads back as the compact class here — the
        // `+∞` rule above applies to the pure classifier.
        context.update_from_size(f32::NAN, f32::INFINITY);
        assert_eq!(context.width_dp, 0.0);
        assert_eq!(context.height_dp, 0.0);
        assert_eq!(context.width_breakpoint(), Breakpoint::Compact);
    }

    #[test]
    fn update_from_size_recomputes_both_classes_and_keeps_insets() {
        let mut context =
            Md3ViewportContext::new(400.0, 300.0).with_safe_area(SafeAreaInsets::uniform(8.0));
        assert_eq!(context.width_breakpoint(), Breakpoint::Compact);
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Compact);

        context.update_from_size(1000.0, 1000.0);
        assert_eq!(context.width_dp, 1000.0);
        assert_eq!(context.height_dp, 1000.0);
        assert_eq!(context.width_breakpoint(), Breakpoint::Expanded);
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Expanded);
        assert_eq!(context.safe_area, SafeAreaInsets::uniform(8.0));
        assert_eq!(context.safe_width_dp(), 984.0);
    }

    #[test]
    fn default_context_is_compact_without_insets() {
        let context = Md3ViewportContext::default();
        assert_eq!(context.width_breakpoint(), Breakpoint::Compact);
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Compact);
        assert!(context.safe_area.is_zero());
        assert!(context.view_insets.is_zero());
        assert_eq!(context.display_features, Vec::new());
        assert_eq!(context.usable_width_dp(), 0.0);
    }

    #[test]
    fn view_insets_are_host_set_and_survive_size_updates() {
        // Flutter's `MediaQuery.viewInsets` (`media_query.dart`) carries the
        // keyboard inset; Bevy has no desktop equivalent, so the host owns
        // the field and a resize must not clear it.
        let mut context = Md3ViewportContext::new(400.0, 800.0)
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        assert_eq!(context.view_insets.bottom, 300.0);

        context.update_from_size(800.0, 600.0);
        assert_eq!(context.view_insets.bottom, 300.0);
        assert!(context.safe_area.is_zero());
    }

    #[test]
    fn orientation_matches_flutter_square_is_portrait() {
        // Flutter `Orientation` (`widgets/media_query.dart`): landscape iff
        // width > height; a square viewport is portrait.
        assert_eq!(
            Md3ViewportContext::new(600.0, 600.0).orientation(),
            ViewportOrientation::Portrait
        );
        assert_eq!(
            Md3ViewportContext::new(800.0, 600.0).orientation(),
            ViewportOrientation::Landscape
        );
        let mut context = Md3ViewportContext::new(600.0, 800.0);
        assert!(context.is_portrait());
        context.update_from_size(800.0, 400.0);
        assert!(context.is_landscape());
        assert_eq!(context.effective_width_breakpoint(), Breakpoint::Medium);
    }

    #[test]
    fn pixel_ratio_defaults_and_sanitises() {
        let context = Md3ViewportContext::default();
        assert_eq!(context.device_pixel_ratio, 1.0);
        assert_eq!(context.scale_factor(), 1.0);
        assert_eq!(
            Md3ViewportContext::new(100.0, 100.0)
                .with_device_pixel_ratio(2.0)
                .device_pixel_ratio,
            2.0
        );
        assert_eq!(
            Md3ViewportContext::new(100.0, 100.0)
                .with_scale_factor(0.0)
                .scale_factor(),
            1.0
        );
        assert_eq!(
            Md3ViewportContext::new(100.0, 100.0)
                .with_device_pixel_ratio(f32::NAN)
                .effective_device_pixel_ratio(),
            1.0
        );
    }

    #[test]
    fn negative_and_non_finite_insets_never_widen_the_safe_size() {
        let insets = SafeAreaInsets::new(-10.0, f32::NAN, f32::INFINITY, 5.0);
        assert_eq!(insets, SafeAreaInsets::new(0.0, 0.0, 0.0, 5.0));
        assert_eq!(SafeAreaInsets::uniform(-3.0), SafeAreaInsets::uniform(0.0));
        let context =
            Md3ViewportContext::new(100.0, 100.0).with_safe_area(SafeAreaInsets::uniform(-8.0));
        assert_eq!(context.safe_width_dp(), 100.0);
        assert_eq!(
            Md3ViewportContext::new(-50.0, f32::NEG_INFINITY).width_dp,
            0.0
        );
    }

    #[test]
    fn nearest_component_context_shadows_the_resource_fallback() {
        use bevy::app::{App, Update};
        use bevy::ecs::system::Query;
        use std::sync::{Arc, Mutex};

        let mut app = App::new();
        // The resource singleton is present (as in every real app):
        // per-entity contexts must still survive next to it, which is
        // exactly what the wrapper component guarantees under Bevy
        // 0.20's unique-resource semantics.
        app.insert_resource(Md3ViewportContext::new(1600.0, 900.0));
        let pane_context = Md3ViewportContext::new(500.0, 900.0);
        let pane = app
            .world_mut()
            .spawn(super::Md3ViewportContextComponent(pane_context.clone()))
            .id();
        let child = app.world_mut().spawn(ChildOf(pane)).id();
        let orphan = app.world_mut().spawn_empty().id();
        let found: Arc<Mutex<Vec<Option<Md3ViewportContext>>>> = Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            Update,
            move |contexts: Query<&super::Md3ViewportContextComponent>,
                  parents: Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                found.push(nearest_viewport_context(child, &contexts, &parents));
                found.push(nearest_viewport_context(orphan, &contexts, &parents));
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(found[0], Some(pane_context));
        assert_eq!(found[1], None);
    }

    #[test]
    fn padding_derives_from_view_padding_minus_view_insets() {
        // Flutter `MediaQuery.padding = max(0, viewPadding - viewInsets)`
        // (`media_query.dart`); the keyboard case collapses the bottom.
        let context = Md3ViewportContext::new(400.0, 800.0)
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        assert_eq!(context.padding(), SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0));

        // Legacy path: neither field driven, mirrored safe area wins.
        let legacy =
            Md3ViewportContext::new(400.0, 800.0).with_safe_area(SafeAreaInsets::uniform(8.0));
        assert_eq!(legacy.padding(), SafeAreaInsets::uniform(8.0));

        // Only `view_insets` driven (the keyboard): the legacy safe area
        // is the basis, so only the bottom edge collapses instead of the
        // whole padding deriving against an all-zero view padding.
        let keyboard_only = Md3ViewportContext::new(400.0, 800.0)
            .with_safe_area(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        assert_eq!(
            keyboard_only.padding(),
            SafeAreaInsets::new(47.0, 0.0, 0.0, 0.0)
        );

        // Direct field writes (no `with_view_padding`): a zero
        // `view_padding` still falls back to `safe_area` as the basis.
        let mut direct = Md3ViewportContext::new(400.0, 800.0);
        direct.safe_area = SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0);
        direct.view_insets = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        assert_eq!(direct.padding(), SafeAreaInsets::default());
        assert_eq!(direct.view_padding.bottom, 0.0);

        // Only `view_insets` driven by direct field writes (the
        // builders above mirror `safe_area` into `view_padding`, so
        // they cannot exercise the fallback): the top notch inset is
        // retained while the keyboard collapses only the bottom
        // (`max(0, viewPadding - viewInsets)`, `media_query.dart`).
        let mut keyboard_direct = Md3ViewportContext::new(400.0, 800.0);
        keyboard_direct.safe_area = SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0);
        keyboard_direct.view_insets = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        assert_eq!(
            keyboard_direct.padding(),
            SafeAreaInsets::new(47.0, 0.0, 0.0, 0.0)
        );

        // Partially driven `view_padding`: the fallback is per edge —
        // the driven top wins over `safe_area`, the undriven edges
        // inherit theirs, and the keyboard then collapses only the
        // bottom edge of the derived padding.
        let mut partial = Md3ViewportContext::new(400.0, 800.0);
        partial.safe_area = SafeAreaInsets::new(47.0, 8.0, 34.0, 12.0);
        partial.view_padding = SafeAreaInsets::new(24.0, 0.0, 0.0, 0.0);
        partial.view_insets = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        assert_eq!(
            partial.view_padding_basis(),
            SafeAreaInsets::new(24.0, 8.0, 34.0, 12.0)
        );
        assert_eq!(partial.padding(), SafeAreaInsets::new(24.0, 8.0, 0.0, 12.0));
    }

    #[test]
    fn safe_area_bridge_writes_derived_padding_to_foundation() {
        use bevy::app::{App, Update};

        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(400.0, 800.0)
                .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 0.0))
                .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0)),
        )
        .insert_resource(bevy_ui_foundation::SafeAreaInsets::default())
        .insert_resource(bevy_ui_foundation::ViewPaddingInsets::default())
        .add_systems(Update, crate::sync_md3_safe_area_bridge_system);
        app.update();
        let insets = app.world().resource::<bevy_ui_foundation::SafeAreaInsets>();
        assert_eq!((insets.top, insets.bottom), (24.0, 0.0));
        let view_padding = app
            .world()
            .resource::<bevy_ui_foundation::ViewPaddingInsets>();
        assert_eq!(view_padding.bottom, 34.0);

        // Legacy hosts (neither md3 field driven) keep their foundation
        // values untouched — the foundation stays the source of truth.
        let mut legacy_app = App::new();
        legacy_app
            .insert_resource(Md3ViewportContext::new(400.0, 800.0))
            .insert_resource(bevy_ui_foundation::SafeAreaInsets::new(0.0, 0.0, 12.0, 0.0))
            .insert_resource(bevy_ui_foundation::ViewPaddingInsets::default())
            .add_systems(Update, crate::sync_md3_safe_area_bridge_system);
        legacy_app.update();
        assert_eq!(
            legacy_app
                .world()
                .resource::<bevy_ui_foundation::SafeAreaInsets>()
                .bottom,
            12.0
        );
    }

    #[test]
    fn viewport_sync_keyboard_cycle_never_loses_the_basis() {
        use bevy::app::{App, Update};

        // Regression (A1): the host drives only the Md3 keyboard inset
        // (`view_insets.bottom = 300`) while the basis (`view_padding`
        // bottom 34) lives in the foundation resource. The derived
        // padding must shrink in both truths without ever overwriting
        // the basis — no monotone shrink loop across frames — and
        // closing the keyboard restores the full padding.
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(400.0, 800.0))
            .insert_resource(bevy_ui_foundation::SafeAreaInsets::default())
            .insert_resource(bevy_ui_foundation::ViewPaddingInsets::new(
                0.0, 0.0, 34.0, 0.0,
            ))
            .insert_resource(bevy_ui_foundation::ViewInsets::default())
            .add_systems(Update, crate::sync_md3_viewport_context_system);
        // Priming frame materialises the foundation basis into the Md3
        // context (and the derived padding into both safe-area mirrors).
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy_ui_foundation::SafeAreaInsets>()
                .bottom,
            34.0
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .view_padding
                .bottom,
            34.0
        );

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .view_insets = SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0);
        for _frame in 0..3 {
            app.update();
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                    .bottom,
                34.0,
                "the basis survives every keyboard frame"
            );
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::SafeAreaInsets>()
                    .bottom,
                0.0,
                "derived padding collapses under the keyboard"
            );
            assert_eq!(
                app.world()
                    .resource::<Md3ViewportContext>()
                    .view_padding
                    .bottom,
                34.0
            );
            assert_eq!(
                app.world()
                    .resource::<Md3ViewportContext>()
                    .safe_area
                    .bottom,
                0.0
            );
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::ViewInsets>()
                    .bottom,
                300.0
            );
        }

        // Keyboard closes: the full basis padding comes back.
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .view_insets = SafeAreaInsets::default();
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy_ui_foundation::SafeAreaInsets>()
                .bottom,
            34.0
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .safe_area
                .bottom,
            34.0
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .padding()
                .bottom,
            34.0
        );
    }

    #[test]
    fn viewport_sync_keyboard_first_frame_keeps_the_legacy_basis() {
        use bevy::app::{App, Update};

        // Regression (A1 variant): the keyboard is already open on the
        // very first sync, and only the legacy safe area carries the
        // basis — no `view_padding` was ever driven. The basis must be
        // adopted (not derived against zero and discarded), survive
        // repeated frames, and restore the padding when the keyboard
        // closes (`max(0, basis - view_insets)`, `media_query.dart`).
        let mut app = App::new();
        app.insert_resource(
            Md3ViewportContext::new(400.0, 800.0)
                .with_safe_area(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
                .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0)),
        )
        .insert_resource(bevy_ui_foundation::SafeAreaInsets::default())
        .insert_resource(bevy_ui_foundation::ViewPaddingInsets::default())
        .insert_resource(bevy_ui_foundation::ViewInsets::default())
        .add_systems(Update, crate::sync_md3_viewport_context_system);
        for _frame in 0..3 {
            app.update();
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                    .bottom,
                34.0,
                "the legacy basis is adopted on the first frame"
            );
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::SafeAreaInsets>()
                    .bottom,
                0.0
            );
            assert_eq!(
                app.world()
                    .resource::<bevy_ui_foundation::ViewInsets>()
                    .bottom,
                300.0
            );
        }
        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .view_insets = SafeAreaInsets::default();
        app.update();
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .padding()
                .bottom,
            34.0
        );

        // Same first-frame shape driven from the foundation side only:
        // legacy `SafeAreaInsets` basis plus an open keyboard.
        let mut foundation_app = App::new();
        foundation_app
            .insert_resource(Md3ViewportContext::new(400.0, 800.0))
            .insert_resource(bevy_ui_foundation::SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .insert_resource(bevy_ui_foundation::ViewPaddingInsets::default())
            .insert_resource(bevy_ui_foundation::ViewInsets::new(0.0, 0.0, 300.0, 0.0))
            .add_systems(Update, crate::sync_md3_viewport_context_system);
        for _frame in 0..3 {
            foundation_app.update();
            assert_eq!(
                foundation_app
                    .world()
                    .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                    .bottom,
                34.0
            );
            assert_eq!(
                foundation_app
                    .world()
                    .resource::<bevy_ui_foundation::SafeAreaInsets>()
                    .bottom,
                0.0
            );
        }
        foundation_app
            .world_mut()
            .resource_mut::<bevy_ui_foundation::ViewInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        foundation_app.update();
        assert_eq!(
            foundation_app
                .world()
                .resource::<bevy_ui_foundation::SafeAreaInsets>()
                .bottom,
            34.0
        );
    }

    #[test]
    fn viewport_sync_legacy_safe_area_change_becomes_the_basis() {
        use bevy::app::{App, Update};

        // Legacy hosts drive only the safe-area mirrors (foundation
        // resource or the context field) and never `view_padding`: with
        // no view insets open, such a write is a basis write in the old
        // model and must move both basis mirrors — mid-run, not just on
        // the first frame.
        let mut app = App::new();
        app.insert_resource(Md3ViewportContext::new(400.0, 800.0))
            .insert_resource(bevy_ui_foundation::SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .insert_resource(bevy_ui_foundation::ViewPaddingInsets::default())
            .insert_resource(bevy_ui_foundation::ViewInsets::default())
            .add_systems(Update, crate::sync_md3_viewport_context_system);
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                .bottom,
            34.0
        );

        app.world_mut()
            .resource_mut::<bevy_ui_foundation::SafeAreaInsets>()
            .set(0.0, 0.0, 20.0, 0.0);
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                .bottom,
            20.0,
            "the foundation legacy write moved the basis"
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .view_padding
                .bottom,
            20.0
        );

        app.world_mut()
            .resource_mut::<Md3ViewportContext>()
            .safe_area = SafeAreaInsets::new(0.0, 0.0, 8.0, 0.0);
        app.update();
        assert_eq!(
            app.world()
                .resource::<bevy_ui_foundation::ViewPaddingInsets>()
                .bottom,
            8.0,
            "the Md3 legacy write moved the basis"
        );
        assert_eq!(
            app.world()
                .resource::<Md3ViewportContext>()
                .padding()
                .bottom,
            8.0
        );
    }

    #[test]
    fn derived_classes_follow_direct_dimension_and_ratio_writes() {
        // WP-10/A15: the classes, orientation, and scale factor are
        // computed from the stored dimensions/ratio, so direct field
        // writes can never leave a stale stored copy behind — the
        // old public `scale_factor` field desync (ADAPT-17) is gone
        // because there is only one pixel-ratio field left.
        let mut context = Md3ViewportContext::new(400.0, 800.0);
        assert_eq!(context.width_breakpoint(), Breakpoint::Compact);
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Medium);
        assert_eq!(context.orientation(), ViewportOrientation::Portrait);

        context.width_dp = 1000.0;
        context.height_dp = 300.0;
        assert_eq!(context.width_breakpoint(), Breakpoint::Expanded);
        assert_eq!(context.height_breakpoint(), HeightBreakpoint::Compact);
        assert_eq!(context.orientation(), ViewportOrientation::Landscape);

        context.device_pixel_ratio = 2.5;
        assert_eq!(context.scale_factor(), 2.5);
        assert_eq!(context.effective_device_pixel_ratio(), 2.5);

        // Corrupt direct writes degrade like the pure classifiers:
        // `NaN` dimensions classify compact/portrait, a corrupt
        // ratio sanitises to `1.0`.
        context.width_dp = f32::NAN;
        context.device_pixel_ratio = f32::NAN;
        assert_eq!(context.width_breakpoint(), Breakpoint::Compact);
        assert_eq!(context.scale_factor(), 1.0);
    }

    #[test]
    fn insets_sanitise_and_consumer_insets_resolve_directionally() {
        use crate::core::layout::Md3EdgeInsets;
        use crate::foundations::theme::LayoutDirection;

        // Physical viewport insets only sanitise (WP-10 alias of the
        // foundation type); directional resolution lives on the
        // consumer type `Md3EdgeInsets`.
        let raw = SafeAreaInsets {
            top: 24.0,
            right: -4.0,
            bottom: f32::NAN,
            left: 12.0,
        };
        assert_eq!(raw.sanitized(), SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0));
        let asymmetric = Md3EdgeInsets::new(1.0, 2.0, 3.0, 4.0);
        assert_eq!(asymmetric.resolve(LayoutDirection::Ltr), asymmetric);
        assert_eq!(
            asymmetric.resolve(LayoutDirection::Rtl),
            Md3EdgeInsets::new(1.0, 4.0, 3.0, 2.0)
        );
    }

    #[test]
    fn foundation_insets_are_the_md3_insets() {
        // WP-10: `breakpoints::SafeAreaInsets` is a type alias of the
        // foundation resource type, so sanitising a raw foundation
        // value is the whole conversion — direct field writes
        // (negative, non-finite) collapse to zero exactly like the
        // foundation sync sanitises.
        let raw = bevy_ui_foundation::SafeAreaInsets {
            top: 24.0,
            right: -4.0,
            bottom: f32::NAN,
            left: 12.0,
        };
        let converted: SafeAreaInsets = raw.sanitized();
        assert_eq!(converted, SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0));
        assert_eq!(converted.horizontal(), 12.0);
        assert_eq!(converted.vertical(), 24.0);
        assert!(!converted.is_zero());
        assert!(SafeAreaInsets::default().is_zero());
    }

    #[test]
    fn hinge_halves_the_usable_width_but_keeps_the_raw_window_class() {
        use super::{DisplayFeature, DisplayFeatureType, DisplayRect};
        use bevy::math::Vec2;

        // Flutter's canonical vertical hinge (`display_feature_sub_screen_test.dart:17`):
        // bounds `390..410` split an 800x600 view into 390dp sub-screens.
        let hinge_800 = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            super::DisplayFeatureState::Unknown,
        );
        let context = Md3ViewportContext::new(800.0, 600.0).with_display_features(vec![hinge_800]);
        assert_eq!(
            context.width_breakpoint(),
            Breakpoint::Medium,
            "the raw window class is retained (800 dp)"
        );
        assert_eq!(context.usable_width_dp(), 390.0);
        assert_eq!(context.effective_width_breakpoint(), Breakpoint::Compact);
        assert_eq!(
            context.closest_sub_screen(Vec2::ZERO),
            DisplayRect::new(0.0, 0.0, 390.0, 600.0)
        );
        // Anchor inside the right screen picks it (`:36-63` of the
        // Flutter test): (600, 300) -> the 390-wide screen at (410, 0).
        assert_eq!(
            context.closest_sub_screen(Vec2::new(600.0, 300.0)),
            DisplayRect::new(410.0, 0.0, 800.0, 600.0)
        );

        // ADAPT-03 acceptance shape: a 1600dp unfolded window (raw
        // ExtraLarge) whose hinge sits at 790..810 has 790dp
        // sub-screens — medium, not extra-large.
        let hinge_1600 = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            super::DisplayFeatureState::Unknown,
        );
        let unfolded =
            Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![hinge_1600]);
        assert_eq!(unfolded.width_breakpoint(), Breakpoint::ExtraLarge);
        assert_eq!(unfolded.usable_width_dp(), 790.0);
        assert_eq!(
            unfolded.effective_width_breakpoint(),
            Breakpoint::Medium,
            "classification follows the sub-screen, not the unfolded width"
        );
        assert_eq!(
            unfolded.safe_width_dp(),
            1600.0,
            "insets-only width unchanged"
        );
    }

    #[test]
    fn posture_and_non_splitting_features_follow_the_flutter_obstruction_test() {
        use super::{DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect};

        // Half-opened zero-height fold (`display_feature_sub_screen_test.dart:196-224`):
        // obstructs via posture alone and splits top/bottom, so the
        // usable height is 300dp while the width is untouched.
        let half_opened = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureHalfOpened,
        );
        let context =
            Md3ViewportContext::new(800.0, 600.0).with_display_features(vec![half_opened]);
        assert_eq!(context.usable_width_dp(), 800.0);
        assert_eq!(context.usable_height_dp(), 300.0);
        assert_eq!(
            context.effective_height_breakpoint(),
            HeightBreakpoint::Compact
        );

        // The same fold flat (`postureFlat`, zero height) does not
        // obstruct (`display_feature_sub_screen.dart:132-139`): the
        // full 800x600 window stays usable.
        let flat = DisplayFeature::new(
            DisplayRect::new(0.0, 300.0, 800.0, 300.0),
            DisplayFeatureType::Fold,
            DisplayFeatureState::PostureFlat,
        );
        let flat_context = Md3ViewportContext::new(800.0, 600.0).with_display_features(vec![flat]);
        assert_eq!(flat_context.usable_width_dp(), 800.0);
        assert_eq!(flat_context.usable_height_dp(), 600.0);
        assert_eq!(
            flat_context.effective_height_breakpoint(),
            HeightBreakpoint::Medium
        );

        // Non-splitting cutouts (span neither dimension) leave the
        // whole screen usable (Flutter's non-splitting case).
        let cutouts = vec![
            DisplayFeature::new(
                DisplayRect::new(100.0, 0.0, 700.0, 100.0),
                DisplayFeatureType::Cutout,
                DisplayFeatureState::Unknown,
            ),
            DisplayFeature::new(
                DisplayRect::new(100.0, 500.0, 700.0, 600.0),
                DisplayFeatureType::Cutout,
                DisplayFeatureState::Unknown,
            ),
        ];
        let cutout_context = Md3ViewportContext::new(800.0, 600.0).with_display_features(cutouts);
        assert_eq!(cutout_context.usable_width_dp(), 800.0);
        assert_eq!(cutout_context.usable_height_dp(), 600.0);
    }

    #[test]
    fn usable_size_matches_foundation_closest_sub_screen_at_the_origin() {
        use super::{DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect};
        use bevy::math::Vec2;

        // The allocation-free origin specialization must agree with
        // the foundation sub-screen arithmetic at anchor (0, 0) for
        // every feature shape, including quadrants and edge hinges.
        let vertical = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let horizontal = DisplayFeature::new(
            DisplayRect::new(0.0, 290.0, 800.0, 310.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let left_edge = DisplayFeature::new(
            DisplayRect::new(0.0, 0.0, 20.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::PostureFlat,
        );
        let cases: Vec<Vec<DisplayFeature>> = vec![
            vec![vertical],
            vec![horizontal, vertical],
            vec![left_edge],
            Vec::new(),
        ];
        for features in cases {
            let context =
                Md3ViewportContext::new(800.0, 600.0).with_display_features(features.clone());
            let media = bevy_ui_foundation::MediaQueryData::new(Vec2::new(800.0, 600.0), 1.0)
                .with_display_features(features);
            let foundation = media.closest_sub_screen(Vec2::ZERO);
            assert_eq!(
                context.closest_sub_screen(Vec2::ZERO),
                foundation,
                "general anchor path delegates to the foundation"
            );
            assert_eq!(context.usable_width_dp(), foundation.width());
            assert_eq!(context.usable_height_dp(), foundation.height());
        }
    }

    #[test]
    fn display_features_sanitise_survive_resize_and_combine_with_insets() {
        use super::{DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect};

        // A cutout carrying a posture is repaired to `unknown`
        // (Flutter asserts the pairing, `platform_dispatcher.dart:2722-2726`).
        let mut corrupt = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::PostureFlat,
        );
        assert_eq!(corrupt.state, DisplayFeatureState::Unknown);
        corrupt.bounds.right = -1.0;
        let context = Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![corrupt]);
        assert!(
            context.display_features[0].bounds.right >= context.display_features[0].bounds.left,
            "corrupt direct writes are sanitised on the way in"
        );
        assert!(context.usable_width_dp().is_finite());
        assert!(context.usable_width_dp() <= 1600.0);

        // Posture updates survive a resize (the field is host-fed
        // data, retained like the inset groups).
        let hinge = DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let mut context = Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![hinge]);
        context.update_from_size(1700.0, 900.0);
        assert_eq!(context.display_features.len(), 1);

        // Insets subtract from the sub-screen width, not twice from
        // the window: 790 sub-screen - 48 horizontal insets = 742.
        let with_insets = Md3ViewportContext::new(1600.0, 900.0)
            .with_display_features(vec![DisplayFeature::new(
                DisplayRect::new(790.0, 0.0, 810.0, 900.0),
                DisplayFeatureType::Hinge,
                DisplayFeatureState::Unknown,
            )])
            .with_safe_area(SafeAreaInsets::new(0.0, 24.0, 0.0, 24.0));
        assert_eq!(with_insets.safe_width_dp(), 1552.0);
        assert_eq!(with_insets.usable_width_dp(), 742.0);
        assert_eq!(with_insets.effective_width_breakpoint(), Breakpoint::Medium);
    }
}

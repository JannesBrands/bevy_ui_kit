//! Consolidated [`MediaQueryData`]: the single viewport truth of the
//! foundation, equivalent to Flutter's `MediaQueryData`
//! (`widgets/media_query.dart:206-251,651-909`).
//!
//! Flutter carries every per-view value — logical size, device pixel
//! ratio, the four inset groups, the global text scaler, gesture
//! settings, platform brightness, and the accessibility/navigation
//! flags — in one data object that subtrees shadow through nested
//! `MediaQuery` widgets. In Bevy there is no widget tree, so this type
//! is both a [`Resource`] (the primary window's values, maintained by
//! [`sync_media_query_system`]) and a [`Component`] (a pane/split-screen
//! ancestor hosts its own value for its subtree;
//! [`nearest_media_query`] resolves it). Aspect-precise dependency
//! tracking like Flutter's `MediaQuery` aspects does not exist in ECS
//! and is deliberately not modelled: consumers read the fields they
//! need from the one nearest walk, and `Changed<MediaQueryData>`
//! granularity is enough.
//!
//! Sources, per field group (see [`sync_media_query_system`]):
//! * `size` / `device_pixel_ratio` mirror Bevy's `Window` entities —
//!   the resource follows the primary window (first window as
//!   fallback), and every window entity carries its own component.
//! * `view_padding` / `view_insets` mirror the WP-1 inset resources
//!   (`ViewPaddingInsets` as basis, legacy `SafeAreaInsets` as the
//!   fallback basis while no view padding is driven, `ViewInsets` as
//!   the transient group); `padding()` derives
//!   `max(0, viewPadding - viewInsets)` per edge
//!   (`widgets/media_query.dart:160-165`) exactly like Flutter.
//! * `text_scaler` and `system_gesture_insets` are host-fed and
//!   preserved by the resource sync; a pane component keeps its own,
//!   while the per-window components mirror the resource fields
//!   (seeded at creation, refreshed on resource changes — see
//!   [`sync_media_query_window_components_system`]).
//! * `gesture_settings` mirrors [`GestureConfig::touch_slop_dp`]
//!   (Flutter's `DeviceGestureSettings.touchSlop`,
//!   `widgets/media_query.dart:238`, default `kTouchSlop` = 18dp) —
//!   the existing gesture config stays the single slop source instead
//!   of inventing a second one.
//! * `reduce_motion` (Flutter's `reduceMotion`, the crossfade
//!   preference flag, `media_query.dart:763-767`) synchronises
//!   bidirectionally with [`UiMotionConfig::reduced_motion`]
//!   through the same previous-pair rule as `sync_reduced_motion`;
//!   `disable_animations` is the separate engine flag
//!   (`media_query.dart:734-742`) and stays host-fed — the two
//!   flags are not conflated (WP-9/ADAPT-01).
//! * `display_features` / `display_corner_radii` and the text-style
//!   overrides are host-fed (winit offers no source) and preserved
//!   by the sync; [`MediaQueryData::remove_display_features`]
//!   ports Flutter's surgery (`media_query.dart:1202-1238`) and
//!   `layout::DisplayFeatureSubScreen` consumes the features.
//! * The remaining platform/a11y flags (`platform_brightness` is fed
//!   by the Md3 projection from `Md3Theme.system_is_dark`) are a
//!   documented host-fed data surface with Flutter's defaults; only
//!   the flags with a consumer in this workspace are wired
//!   (`supports_announce` gates the form-validation announcements via
//!   [`supports_announce_for`], WP-28-1/TXT-09).
//!
//! The text-style overrides (`boldText`,
//! `lineHeightScaleFactorOverride`, `letterSpacingOverride`,
//! `wordSpacingOverride`, `media_query.dart:235,241-244`) are stored
//! here and consumed by the `UiText` style sync
//! ([`crate::display::sync_ui_text_style_system`], Flutter
//! `widgets/text.dart:731-750`): `boldText` forces bold weight and the
//! spacing overrides replace the corresponding style fields on
//! `UiText`-owned text. `wordSpacing` and `paragraphSpacing` have no
//! Bevy 0.20 component, so they are carried as stored fields only (no
//! faked shaping effect).

use crate::UiMotionConfig;
use crate::display::TextScaler;
use crate::input::{GestureConfig, K_TOUCH_SLOP};
use crate::layout::{SafeAreaInsets, UiRect, ViewInsets, ViewPaddingInsets};
use crate::numeric::{non_negative_or, positive_or};
use crate::{
    DisplayCornerRadii, DisplayFeature, DisplayRect, avoid_bounds, cap_anchor_point,
    closest_sub_screen as closest_sub_screen_in, sub_screens_in_bounds,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut};
use bevy::math::Vec2;
use bevy::window::{PrimaryWindow, Window};

/// Maximum ancestors [`nearest_media_query`] walks (malformed guard),
/// matching `MAX_TEXT_SCALER_DEPTH`/`MAX_VIEWPORT_CONTEXT_DEPTH`.
pub const MAX_MEDIA_QUERY_DEPTH: usize = 64;

/// Platform brightness, mirroring Flutter's `Brightness`
/// (`painting/basic_types.dart`), carried by
/// `MediaQueryData.platformBrightness` (`media_query.dart:223`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PlatformBrightness {
    /// Light appearance (Flutter's default, `media_query.dart:223`).
    #[default]
    Light,
    /// Dark appearance.
    Dark,
}

impl PlatformBrightness {
    /// Every brightness in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    /// Returns `true` for [`Self::Dark`].
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    /// Returns `true` for [`Self::Light`].
    #[must_use]
    pub const fn is_light(self) -> bool {
        matches!(self, Self::Light)
    }

    /// Maps a `system_is_dark`-style host flag onto a brightness
    /// (the Md3 theme's OS hint, `Md3Theme.system_is_dark`).
    #[must_use]
    pub const fn from_system_is_dark(system_is_dark: bool) -> Self {
        if system_is_dark {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

/// How the platform expects navigation to be driven, mirroring
/// Flutter's `NavigationMode` (`media_query.dart:2424-2441`); the
/// default is `traditional` (`media_query.dart:237`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NavigationMode {
    /// Traditional keyboard-and-mouse navigation (the default).
    #[default]
    Traditional,
    /// Directional (arrow-key/D-pad) navigation.
    Directional,
    /// Touch-first navigation.
    Touch,
}

impl NavigationMode {
    /// Every navigation mode in stable declaration order.
    pub const ALL: [Self; 3] = [Self::Traditional, Self::Directional, Self::Touch];

    /// Returns `true` for [`Self::Traditional`] (arrow keys move the
    /// caret, like a desktop text field).
    #[must_use]
    pub const fn is_traditional(self) -> bool {
        matches!(self, Self::Traditional)
    }

    /// Returns `true` for [`Self::Directional`].
    #[must_use]
    pub const fn is_directional(self) -> bool {
        matches!(self, Self::Directional)
    }

    /// Returns `true` for [`Self::Touch`].
    #[must_use]
    pub const fn is_touch(self) -> bool {
        matches!(self, Self::Touch)
    }
}

/// Media orientation derived from the logical size, mirroring
/// Flutter's `Orientation` (`media_query.dart:34-41`): landscape iff
/// `width > height`, a square size is portrait
/// (`media_query.dart:913-915`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MediaQueryOrientation {
    /// Height dominates (square counts as portrait).
    #[default]
    Portrait,
    /// Width strictly dominates height.
    Landscape,
}

impl MediaQueryOrientation {
    /// Every orientation in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Portrait, Self::Landscape];

    /// Classifies a logical size: landscape iff `width > height`
    /// (unbounded/degenerate sizes fall to portrait through the
    /// comparison, like Flutter's getter).
    #[must_use]
    pub const fn from_size(size: Vec2) -> Self {
        if size.x > size.y {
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

/// Sanitises a touch slop: finite and `>= 0.0` passes, anything else
/// collapses to Flutter's `kTouchSlop` (`gestures/constants.dart`),
/// the same fallback the gesture slop resolution uses.
const fn sanitize_touch_slop(touch_slop_dp: f32) -> f32 {
    if touch_slop_dp.is_finite() && touch_slop_dp >= 0.0 {
        touch_slop_dp
    } else {
        K_TOUCH_SLOP
    }
}

/// Per-view gesture settings (Flutter's `DeviceGestureSettings`).
///
/// Carries the one value this workspace consumes: the touch slop in
/// logical pixels (`MediaQueryData.gestureSettings`,
/// `gestures/gesture_settings.dart:23-41`, `media_query.dart:238`,
/// default `kTouchSlop`).
///
/// The foundation sync mirrors it from [`GestureConfig`] (one-way:
/// the config resource stays the single slop source), so a host that
/// wants a different slop changes the config — or sets this field on
/// a per-pane [`MediaQueryDataComponent`], which the sync preserves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureSettings {
    /// Movement in logical pixels after which a press is no longer
    /// stationary (Flutter's `touchSlop`).
    pub touch_slop_dp: f32,
}

impl Default for GestureSettings {
    /// Flutter's default: `DeviceGestureSettings(touchSlop: kTouchSlop)`
    /// with `kTouchSlop` = 18dp (`media_query.dart:238`).
    fn default() -> Self {
        Self::new(K_TOUCH_SLOP)
    }
}

impl GestureSettings {
    /// Creates settings from a touch slop, sanitised (non-finite or
    /// negative collapses to `kTouchSlop`, 18dp).
    #[must_use]
    pub const fn new(touch_slop_dp: f32) -> Self {
        Self {
            touch_slop_dp: sanitize_touch_slop(touch_slop_dp),
        }
    }

    /// Mirrors the touch slop of a [`GestureConfig`] (the sync's
    /// one-way source; see the type docs).
    #[must_use]
    pub const fn from_config(config: &GestureConfig) -> Self {
        Self::new(config.touch_slop_dp)
    }

    /// Returns a sanitised copy, repairing a direct field write
    /// (non-finite or negative collapses to `kTouchSlop`).
    #[must_use]
    pub const fn sanitized(self) -> Self {
        Self::new(self.touch_slop_dp)
    }
}

/// Collapses a non-finite or negative logical dimension to `0.0`.
const fn sanitize_dimension(dimension: f32) -> f32 {
    non_negative_or(dimension, 0.0)
}

/// Collapses a non-finite or non-positive pixel ratio to `1.0`
/// (Flutter's `devicePixelRatio` default, `media_query.dart:215`).
const fn sanitize_device_pixel_ratio(device_pixel_ratio: f32) -> f32 {
    positive_or(device_pixel_ratio, 1.0)
}

/// Sanitises a line-height scale-factor override: finite and
/// `>= 0.0` passes, anything else collapses to `None` (the override
/// is absent). A negative factor would invert line boxes, which
/// Flutter's `TextStyle.height` assertion rejects in spirit
/// (`painting/text_style.dart:514` asserts only against `NaN`; the
/// `UiText::line_height` builder applies the same `>= 0.0` rule).
const fn sanitize_line_height_override(value: Option<f32>) -> Option<f32> {
    match value {
        Some(factor) if factor.is_finite() && factor >= 0.0 => Some(factor),
        _ => None,
    }
}

/// Sanitises a letter/word-spacing override: any finite value passes
/// (negative spacing is legitimate, `media_query.dart:865-891`),
/// non-finite collapses to `None`.
const fn sanitize_spacing_override(value: Option<f32>) -> Option<f32> {
    match value {
        Some(spacing) if spacing.is_finite() => Some(spacing),
        _ => None,
    }
}

/// Returns a sanitised copy of an inset group (every edge clamped to
/// `>= 0.0`, non-finite to `0.0`) for direct field writes.
const fn sanitize_insets(insets: SafeAreaInsets) -> SafeAreaInsets {
    SafeAreaInsets::new(insets.top, insets.right, insets.bottom, insets.left)
}

/// Returns a sanitised text scaler, rebuilding `Clamped` bounds
/// through the constructor so a direct variant literal cannot smuggle
/// non-finite factors past [`MediaQueryData::sanitized`]. `Custom`
/// function pointers pass through (their *results* are sanitised on
/// every [`TextScaler::resolve_factor`] read).
fn sanitize_text_scaler(scaler: TextScaler) -> TextScaler {
    scaler.sanitized()
}

/// The consolidated per-view media values (Flutter's
/// `MediaQueryData`, `media_query.dart:206-251`).
///
/// The app-wide singleton is this type as a [`Resource`]; the
/// per-entity form is [`MediaQueryDataComponent`]. The split is
/// forced by Bevy 0.20's resource model: `derive(Resource)` registers
/// a required `IsResource` marker whose `on_insert` hook *removes*
/// any second instance of the type, so a resource type cannot also
/// live as a component on window/pane entities (inserting it there
/// would be silently dropped once the singleton exists).
/// [`nearest_media_query`] resolves the component a
/// pane ancestor hosts over the resource fallback. The fields are
/// public (the host-fed data surface), so direct writes are possible;
/// [`Self::sanitized`] and every read derived here repair corrupt
/// values (non-finite/negative dimensions and insets collapse to
/// `0.0`, a corrupt pixel ratio to `1.0`, a corrupt touch slop to
/// `kTouchSlop`) exactly like the neighbouring inset resources.
///
/// `padding` is *derived*, never stored:
/// `max(0, viewPadding - viewInsets)` per edge
/// (`media_query.dart:160-165`). [`Self::remove_padding`] therefore
/// expresses Flutter's stored-field surgery on `view_padding` alone —
/// removing an edge reduces the basis by the derived padding amount,
/// which reproduces the Flutter result for the derived value while
/// keeping the residual view padding for `maintainBottomViewPadding`
/// consumers (`media_query.dart:1101-1106`, `safe_area.dart:117-119`).
#[derive(Debug, Clone, PartialEq, Resource)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Flutter's MediaQueryData flag surface is defined as individual bools (media_query.dart:228-236); grouping them would break the host-fed field parity"
)]
pub struct MediaQueryData {
    /// Logical size of the view (Flutter's `size`,
    /// `media_query.dart:214`; initially `Size.zero`).
    pub size: Vec2,
    /// Physical/logical pixel ratio (Flutter's `devicePixelRatio`,
    /// `media_query.dart:215`; initially `1.0`). One field: unlike
    /// `Md3ViewportContext` there is no second scale-factor alias.
    pub device_pixel_ratio: f32,
    /// Full platform insets before transient UI shrank them
    /// (Flutter's `viewPadding`, `media_query.dart:227`): the basis
    /// [`Self::padding`] derives from.
    pub view_padding: SafeAreaInsets,
    /// Transient system-UI insets such as the software keyboard
    /// (Flutter's `viewInsets`, `media_query.dart:225`).
    pub view_insets: SafeAreaInsets,
    /// Insets reserved for system gestures (Flutter's
    /// `systemGestureInsets`, `media_query.dart:226`). Host-fed only:
    /// no foundation resource carries it, and the sync preserves it.
    pub system_gesture_insets: SafeAreaInsets,
    /// Global text scaler (Flutter's `textScaler`,
    /// `media_query.dart:222`; initially `TextScaler.linear(1.0)`).
    /// Host/OS-fed and preserved by the sync; subtree
    /// [`TextScaler`] components still shadow it per node.
    pub text_scaler: TextScaler,
    /// Gesture settings (Flutter's `gestureSettings`,
    /// `media_query.dart:238`); the sync mirrors
    /// [`GestureConfig::touch_slop_dp`] into the resource.
    pub gesture_settings: GestureSettings,
    /// Platform brightness (Flutter's `platformBrightness`,
    /// `media_query.dart:223`; initially [`PlatformBrightness::Light`]).
    /// Host-fed — in Md3 apps the projection sync feeds it from
    /// `Md3Theme.system_is_dark`.
    pub platform_brightness: PlatformBrightness,
    /// Whether animations are disabled (Flutter's
    /// `disableAnimations`, `media_query.dart:233`): the engine
    /// flag for framework animations as a whole
    /// (`media_query.dart:734-742`). Host-fed and preserved by the
    /// sync; the crossfade preference is the separate
    /// [`Self::reduce_motion`] field the sync does drive.
    pub disable_animations: bool,
    /// Whether an accessibility service drives navigation (Flutter's
    /// `accessibleNavigation`, `media_query.dart:229`).
    pub accessible_navigation: bool,
    /// Whether the OS inverts colors (Flutter's `invertColors`,
    /// `media_query.dart:230`).
    pub invert_colors: bool,
    /// Whether the platform requests high contrast (Flutter's
    /// `highContrast`, `media_query.dart:231`).
    pub high_contrast: bool,
    /// Whether switches show on/off labels (Flutter's
    /// `onOffSwitchLabels`, `media_query.dart:232`).
    pub on_off_switch_labels: bool,
    /// Whether the platform requests bold text (Flutter's
    /// `boldText`, `media_query.dart:235`).
    pub bold_text: bool,
    /// Whether accessibility announcements are supported (Flutter's
    /// `supportsAnnounce`, `media_query.dart:236`).
    pub supports_announce: bool,
    /// Whether the 24-hour clock format is forced (Flutter's
    /// `alwaysUse24HourFormat`, `media_query.dart:228`).
    pub always_use_24_hour_format: bool,
    /// Platform navigation mode (Flutter's `navigationMode`,
    /// `media_query.dart:237`; initially `traditional`).
    pub navigation_mode: NavigationMode,
    /// Display features in view coordinates (Flutter's
    /// `displayFeatures`, `media_query.dart:239`; initially empty).
    /// Host-fed — winit reports none — and preserved by the sync;
    /// consumed by [`crate::layout::DisplayFeatureSubScreen`].
    pub display_features: Vec<DisplayFeature>,
    /// Physical display corner radii in logical pixels (Flutter's
    /// `displayCornerRadii`, `media_query.dart:245`; initially
    /// `None` — unknown, as on hosts without rounded displays).
    /// Host-fed and preserved by the sync; convert engine
    /// physical-pixel values with
    /// [`DisplayCornerRadii::from_physical`].
    pub display_corner_radii: Option<DisplayCornerRadii>,
    /// Whether motion should be reduced for crossfades (Flutter's
    /// `reduceMotion`, `media_query.dart:234`): synchronised with
    /// [`UiMotionConfig::reduced_motion`] by the foundation sync,
    /// unlike the separate engine flag [`Self::disable_animations`].
    pub reduce_motion: bool,
    /// Whether the platform shows a system context menu (Flutter's
    /// `supportsShowingSystemContextMenu`,
    /// `media_query.dart:240`; initially `false`). Host-fed data
    /// surface, preserved by the sync.
    pub supports_showing_system_context_menu: bool,
    /// Line-height scale-factor override (Flutter's
    /// `lineHeightScaleFactorOverride`, `media_query.dart:241,863`;
    /// initially `None`). When set, `UiText`-owned text drives its
    /// `LineHeight` as `RelativeToFont(factor)`, replacing any
    /// authored/inherited height (`widgets/text.dart:737-750`).
    pub line_height_scale_factor_override: Option<f32>,
    /// Letter-spacing override in logical pixels (Flutter's
    /// `letterSpacingOverride`, `media_query.dart:242,877`; initially
    /// `None`). When set, `UiText`-owned text drives its
    /// `LetterSpacing` from it, replacing any authored/inherited
    /// value (`widgets/text.dart:738-750`).
    pub letter_spacing_override: Option<f32>,
    /// Word-spacing override in logical pixels (Flutter's
    /// `wordSpacingOverride`, `media_query.dart:243,891`; initially
    /// `None`). Stored host/OS-fed data only: Bevy 0.20 has no
    /// word-spacing component, so no foundation system applies it.
    pub word_spacing_override: Option<f32>,
    /// Paragraph-spacing override for text styles (Flutter's
    /// `paragraphSpacingOverride`, `media_query.dart:244`;
    /// initially `None`). Host-fed, preserved by the sync.
    pub paragraph_spacing_override: Option<f32>,
}

impl Default for MediaQueryData {
    /// Flutter's `MediaQueryData()` defaults (`media_query.dart:214-245`):
    /// zero size, pixel ratio `1.0`, zero insets, linear `1.0` text
    /// scaler, `kTouchSlop` gesture settings, light brightness, every
    /// flag `false`, traditional navigation, no display features,
    /// no corner radii, and no text-style overrides.
    fn default() -> Self {
        Self::new(Vec2::ZERO, 1.0)
    }
}

impl MediaQueryData {
    /// Creates media data from a logical size and pixel ratio with
    /// Flutter's remaining defaults, sanitising both inputs
    /// (non-finite/negative size collapses to `0.0`, a corrupt ratio
    /// to `1.0`).
    #[must_use]
    pub const fn new(size: Vec2, device_pixel_ratio: f32) -> Self {
        Self {
            size: Vec2::new(sanitize_dimension(size.x), sanitize_dimension(size.y)),
            device_pixel_ratio: sanitize_device_pixel_ratio(device_pixel_ratio),
            view_padding: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            view_insets: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            system_gesture_insets: SafeAreaInsets::new(0.0, 0.0, 0.0, 0.0),
            text_scaler: TextScaler::Linear(1.0),
            gesture_settings: GestureSettings::new(K_TOUCH_SLOP),
            platform_brightness: PlatformBrightness::Light,
            disable_animations: false,
            accessible_navigation: false,
            invert_colors: false,
            high_contrast: false,
            on_off_switch_labels: false,
            bold_text: false,
            supports_announce: false,
            always_use_24_hour_format: false,
            navigation_mode: NavigationMode::Traditional,
            display_features: Vec::new(),
            display_corner_radii: None,
            reduce_motion: false,
            supports_showing_system_context_menu: false,
            line_height_scale_factor_override: None,
            letter_spacing_override: None,
            word_spacing_override: None,
            paragraph_spacing_override: None,
        }
    }

    /// Creates media data from a Bevy [`Window`]'s logical size and
    /// scale factor (Flutter's `MediaQueryData.fromView`,
    /// `media_query.dart:325-326`); the inset/platform fields start at
    /// their defaults for the sync (or the host) to fill.
    #[must_use]
    pub fn from_window(window: &Window) -> Self {
        Self::new(
            Vec2::new(window.width(), window.height()),
            window.scale_factor(),
        )
    }

    /// Returns a sanitised copy, repairing direct field writes:
    /// size/insets collapse to `0.0` when non-finite or negative, the
    /// pixel ratio to `1.0`, the touch slop to `kTouchSlop`, and the
    /// text scaler is rebuilt through its sanitising constructors.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.size.x = sanitize_dimension(self.size.x);
        self.size.y = sanitize_dimension(self.size.y);
        self.device_pixel_ratio = sanitize_device_pixel_ratio(self.device_pixel_ratio);
        self.view_padding = sanitize_insets(self.view_padding);
        self.view_insets = sanitize_insets(self.view_insets);
        self.system_gesture_insets = sanitize_insets(self.system_gesture_insets);
        let scaler = std::mem::take(&mut self.text_scaler);
        self.text_scaler = sanitize_text_scaler(scaler);
        self.gesture_settings = self.gesture_settings.sanitized();
        for feature in &mut self.display_features {
            *feature = feature.sanitized();
        }
        self.display_corner_radii = self.display_corner_radii.map(DisplayCornerRadii::sanitized);
        self.line_height_scale_factor_override =
            sanitize_line_height_override(self.line_height_scale_factor_override);
        self.letter_spacing_override = sanitize_spacing_override(self.letter_spacing_override);
        self.word_spacing_override = sanitize_spacing_override(self.word_spacing_override);
        self.paragraph_spacing_override =
            sanitize_spacing_override(self.paragraph_spacing_override);
        self
    }

    /// Derives the usable padding, Flutter's `MediaQuery.padding`:
    /// `max(0, viewPadding - viewInsets)` per edge
    /// (`media_query.dart:160-165`). Both groups are sanitised on
    /// read, so a direct field write cannot produce negative padding.
    #[must_use]
    pub const fn padding(&self) -> SafeAreaInsets {
        let basis = sanitize_insets(self.view_padding);
        let transient = sanitize_insets(self.view_insets);
        SafeAreaInsets::new(
            (basis.top - transient.top).max(0.0),
            (basis.right - transient.right).max(0.0),
            (basis.bottom - transient.bottom).max(0.0),
            (basis.left - transient.left).max(0.0),
        )
    }

    /// Returns the orientation derived from the sanitised logical
    /// size: landscape iff `width > height`, square is portrait
    /// (`media_query.dart:913-915`).
    #[must_use]
    pub const fn orientation(&self) -> MediaQueryOrientation {
        MediaQueryOrientation::from_size(Vec2::new(
            sanitize_dimension(self.size.x),
            sanitize_dimension(self.size.y),
        ))
    }

    /// Returns a copy with the logical size replaced (sanitised).
    ///
    /// This is the `copyWith(size:)` slot of Flutter's `copyWith`
    /// (`media_query.dart:922`); the `with_*` family is this API's
    /// copy-with builder — each method overwrites exactly one field.
    #[must_use]
    pub const fn with_size(mut self, size: Vec2) -> Self {
        self.size = Vec2::new(sanitize_dimension(size.x), sanitize_dimension(size.y));
        self
    }

    /// Returns a copy with the device pixel ratio replaced (sanitised).
    #[must_use]
    pub const fn with_device_pixel_ratio(mut self, device_pixel_ratio: f32) -> Self {
        self.device_pixel_ratio = sanitize_device_pixel_ratio(device_pixel_ratio);
        self
    }

    /// Returns a copy with the view padding (derivation basis)
    /// replaced (sanitised).
    #[must_use]
    pub const fn with_view_padding(mut self, view_padding: SafeAreaInsets) -> Self {
        self.view_padding = sanitize_insets(view_padding);
        self
    }

    /// Returns a copy whose derived [`Self::padding`] equals the
    /// given insets: the basis becomes `padding + view_insets` per
    /// edge, the `copyWith(padding:)` slot under the derived-padding
    /// invariant (see the type docs).
    #[must_use]
    pub const fn with_padding(mut self, padding: SafeAreaInsets) -> Self {
        let transient = sanitize_insets(self.view_insets);
        let padding = sanitize_insets(padding);
        self.view_padding = SafeAreaInsets::new(
            padding.top + transient.top,
            padding.right + transient.right,
            padding.bottom + transient.bottom,
            padding.left + transient.left,
        );
        self
    }

    /// Returns a copy with the transient view insets replaced
    /// (sanitised).
    #[must_use]
    pub const fn with_view_insets(mut self, view_insets: SafeAreaInsets) -> Self {
        self.view_insets = sanitize_insets(view_insets);
        self
    }

    /// Returns a copy with the system gesture insets replaced
    /// (sanitised).
    #[must_use]
    pub const fn with_system_gesture_insets(
        mut self,
        system_gesture_insets: SafeAreaInsets,
    ) -> Self {
        self.system_gesture_insets = sanitize_insets(system_gesture_insets);
        self
    }

    /// Returns a copy with the global text scaler replaced
    /// (sanitised through the scaler constructors).
    #[must_use]
    pub fn with_text_scaler(mut self, text_scaler: TextScaler) -> Self {
        self.text_scaler = sanitize_text_scaler(text_scaler);
        self
    }

    /// Returns a copy with the gesture settings replaced (sanitised).
    #[must_use]
    pub const fn with_gesture_settings(mut self, gesture_settings: GestureSettings) -> Self {
        self.gesture_settings = gesture_settings.sanitized();
        self
    }

    /// Returns a copy with only the touch slop replaced (sanitised).
    #[must_use]
    pub const fn with_touch_slop_dp(mut self, touch_slop_dp: f32) -> Self {
        self.gesture_settings = GestureSettings::new(touch_slop_dp);
        self
    }

    /// Returns a copy with the platform brightness replaced.
    #[must_use]
    pub const fn with_platform_brightness(
        mut self,
        platform_brightness: PlatformBrightness,
    ) -> Self {
        self.platform_brightness = platform_brightness;
        self
    }

    /// Returns a copy with `disableAnimations` replaced.
    #[must_use]
    pub const fn with_disable_animations(mut self, disable_animations: bool) -> Self {
        self.disable_animations = disable_animations;
        self
    }

    /// Returns a copy with `accessibleNavigation` replaced.
    #[must_use]
    pub const fn with_accessible_navigation(mut self, accessible_navigation: bool) -> Self {
        self.accessible_navigation = accessible_navigation;
        self
    }

    /// Returns a copy with `invertColors` replaced.
    #[must_use]
    pub const fn with_invert_colors(mut self, invert_colors: bool) -> Self {
        self.invert_colors = invert_colors;
        self
    }

    /// Returns a copy with `highContrast` replaced.
    #[must_use]
    pub const fn with_high_contrast(mut self, high_contrast: bool) -> Self {
        self.high_contrast = high_contrast;
        self
    }

    /// Returns a copy with `onOffSwitchLabels` replaced.
    #[must_use]
    pub const fn with_on_off_switch_labels(mut self, on_off_switch_labels: bool) -> Self {
        self.on_off_switch_labels = on_off_switch_labels;
        self
    }

    /// Returns a copy with `boldText` replaced.
    #[must_use]
    pub const fn with_bold_text(mut self, bold_text: bool) -> Self {
        self.bold_text = bold_text;
        self
    }

    /// Returns a copy with `supportsAnnounce` replaced.
    #[must_use]
    pub const fn with_supports_announce(mut self, supports_announce: bool) -> Self {
        self.supports_announce = supports_announce;
        self
    }

    /// Returns a copy with `alwaysUse24HourFormat` replaced.
    #[must_use]
    pub const fn with_always_use_24_hour_format(mut self, always_use_24_hour_format: bool) -> Self {
        self.always_use_24_hour_format = always_use_24_hour_format;
        self
    }

    /// Returns a copy with the navigation mode replaced.
    #[must_use]
    pub const fn with_navigation_mode(mut self, navigation_mode: NavigationMode) -> Self {
        self.navigation_mode = navigation_mode;
        self
    }

    /// Returns a copy with the display features replaced
    /// (sanitised per feature).
    #[must_use]
    pub fn with_display_features(mut self, display_features: Vec<DisplayFeature>) -> Self {
        self.display_features = display_features
            .into_iter()
            .map(DisplayFeature::sanitized)
            .collect();
        self
    }

    /// Returns a copy with the display corner radii replaced
    /// (sanitised; `None` clears them).
    #[must_use]
    pub fn with_display_corner_radii(
        mut self,
        display_corner_radii: Option<DisplayCornerRadii>,
    ) -> Self {
        self.display_corner_radii = display_corner_radii.map(DisplayCornerRadii::sanitized);
        self
    }

    /// Returns a copy with `reduceMotion` replaced.
    #[must_use]
    pub const fn with_reduce_motion(mut self, reduce_motion: bool) -> Self {
        self.reduce_motion = reduce_motion;
        self
    }

    /// Returns a copy with
    /// `supportsShowingSystemContextMenu` replaced.
    #[must_use]
    pub const fn with_supports_showing_system_context_menu(
        mut self,
        supports_showing_system_context_menu: bool,
    ) -> Self {
        self.supports_showing_system_context_menu = supports_showing_system_context_menu;
        self
    }

    /// Returns a copy with the line-height scale-factor override
    /// replaced (sanitised: non-finite or negative collapses to
    /// `None`, `media_query.dart:241,863`).
    #[must_use]
    pub const fn with_line_height_scale_factor_override(
        mut self,
        override_factor: Option<f32>,
    ) -> Self {
        self.line_height_scale_factor_override = sanitize_line_height_override(override_factor);
        self
    }

    /// Returns a copy with the letter-spacing override replaced
    /// (sanitised: non-finite collapses to `None`,
    /// `media_query.dart:242,877`).
    #[must_use]
    pub const fn with_letter_spacing_override(
        mut self,
        letter_spacing_override: Option<f32>,
    ) -> Self {
        self.letter_spacing_override = sanitize_spacing_override(letter_spacing_override);
        self
    }

    /// Returns a copy with the word-spacing override replaced
    /// (sanitised: non-finite collapses to `None`,
    /// `media_query.dart:243,891`). Stored only — see the field docs.
    #[must_use]
    pub const fn with_word_spacing_override(mut self, word_spacing_override: Option<f32>) -> Self {
        self.word_spacing_override = sanitize_spacing_override(word_spacing_override);
        self
    }

    /// Returns a copy with the paragraph-spacing override replaced
    /// (non-finite collapses to `None`).
    #[must_use]
    pub const fn with_paragraph_spacing_override(mut self, value: Option<f32>) -> Self {
        self.paragraph_spacing_override = sanitize_spacing_override(value);
        self
    }

    /// Returns a copy with all four text-style overrides replaced
    /// (Flutter's `applyTextStyleOverrides`,
    /// `media_query.dart:1000-1035`): each argument overwrites its
    /// override, `None` clearing it; every other field is kept.
    #[must_use]
    pub const fn apply_text_style_overrides(
        mut self,
        line_height_scale_factor_override: Option<f32>,
        letter_spacing_override: Option<f32>,
        word_spacing_override: Option<f32>,
        paragraph_spacing_override: Option<f32>,
    ) -> Self {
        self.line_height_scale_factor_override =
            sanitize_line_height_override(line_height_scale_factor_override);
        self.letter_spacing_override = sanitize_spacing_override(letter_spacing_override);
        self.word_spacing_override = sanitize_spacing_override(word_spacing_override);
        self.paragraph_spacing_override = sanitize_spacing_override(paragraph_spacing_override);
        self
    }

    /// Returns a copy with the display corner radii replaced
    /// (Flutter's `applyDisplayCornerRadii`,
    /// `media_query.dart:1039-1068`): `None` clears them, every
    /// other field is kept.
    #[must_use]
    pub fn apply_display_corner_radii(
        mut self,
        display_corner_radii: Option<DisplayCornerRadii>,
    ) -> Self {
        self.display_corner_radii = display_corner_radii.map(DisplayCornerRadii::sanitized);
        self
    }
}

/// The per-entity component form of [`MediaQueryData`]: hosted by a
/// window entity (maintained by
/// [`sync_media_query_window_components_system`]) or by a pane
/// ancestor shadowing the resource for its subtree.
///
/// The wrapper exists because Bevy 0.20 enforces singletons for
/// `derive(Resource)` types (see the [`MediaQueryData`] docs): the
/// resource singleton and the per-entity values must be distinct
/// types. [`nearest_media_query`] unwraps this component, so
/// consumers read plain [`MediaQueryData`] values either way.
#[derive(Debug, Clone, PartialEq, Component)]
pub struct MediaQueryDataComponent(pub MediaQueryData);

impl MediaQueryDataComponent {
    /// Creates the component form of `data` (sanitised).
    #[must_use]
    pub fn new(data: MediaQueryData) -> Self {
        Self(data.sanitized())
    }

    /// Returns the inner media data.
    #[must_use]
    pub fn into_inner(self) -> MediaQueryData {
        self.0
    }
}

impl std::ops::Deref for MediaQueryDataComponent {
    type Target = MediaQueryData;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for MediaQueryDataComponent {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<MediaQueryData> for MediaQueryDataComponent {
    fn from(data: MediaQueryData) -> Self {
        Self::new(data)
    }
}

/// Mutable edge refs of `insets` in the canonical flag order
/// (left, top, right, bottom), shared by the `remove_*` family so
/// each edge case is written once instead of four times.
const fn inset_edges_mut(insets: &mut SafeAreaInsets) -> [&mut f32; 4] {
    [
        &mut insets.left,
        &mut insets.top,
        &mut insets.right,
        &mut insets.bottom,
    ]
}

impl MediaQueryData {
    /// Creates a copy with the given edges' padding removed,
    /// mirroring Flutter's `removePadding`
    /// (`media_query.dart:1085-1120`): each removed edge's derived
    /// padding is subtracted from the view padding
    /// (`max(0, viewPadding - padding)`), so the residual view
    /// padding survives for a nested `maintainBottomViewPadding`
    /// consumer while the derived padding on that edge becomes zero.
    /// With every flag `false` the (sanitised) value is returned
    /// unmodified, like Flutter's early return.
    #[must_use]
    pub fn remove_padding(self, remove: UiRect<bool>) -> Self {
        let cleaned = self.sanitized();
        let padding_before = cleaned.padding();
        let mut result = cleaned;
        let flags = [remove.left, remove.top, remove.right, remove.bottom];
        let before = [
            padding_before.left,
            padding_before.top,
            padding_before.right,
            padding_before.bottom,
        ];
        let edges = inset_edges_mut(&mut result.view_padding);
        for index in 0..4 {
            if flags[index] {
                *edges[index] = (*edges[index] - before[index]).max(0.0);
            }
        }
        result
    }

    /// Creates a copy with the given edges' view insets removed,
    /// mirroring Flutter's `removeViewInsets`
    /// (`media_query.dart:1123-1158`): each removed edge reduces the
    /// view padding by the view-inset amount
    /// (`max(0, viewPadding - viewInsets)`) and zeroes the transient
    /// inset, leaving the derived padding on that edge unchanged.
    #[must_use]
    pub fn remove_view_insets(self, remove: UiRect<bool>) -> Self {
        let mut result = self.sanitized();
        let flags = [remove.left, remove.top, remove.right, remove.bottom];
        let insets = [
            result.view_insets.left,
            result.view_insets.top,
            result.view_insets.right,
            result.view_insets.bottom,
        ];
        let padding_edges = inset_edges_mut(&mut result.view_padding);
        let inset_edges = inset_edges_mut(&mut result.view_insets);
        for index in 0..4 {
            if flags[index] {
                *padding_edges[index] = (*padding_edges[index] - insets[index]).max(0.0);
                *inset_edges[index] = 0.0;
            }
        }
        result
    }

    /// Creates a copy with the given edges' view padding removed,
    /// mirroring Flutter's `removeViewPadding`
    /// (`media_query.dart:1161-1198`): each removed edge zeroes the
    /// view padding (and with it the derived padding), leaving the
    /// transient view insets untouched.
    #[must_use]
    pub fn remove_view_padding(self, remove: UiRect<bool>) -> Self {
        let mut result = self.sanitized();
        let flags = [remove.left, remove.top, remove.right, remove.bottom];
        let edges = inset_edges_mut(&mut result.view_padding);
        for index in 0..4 {
            if flags[index] {
                *edges[index] = 0.0;
            }
        }
        result
    }

    /// Returns the sub-screen closest to `anchor` for this media
    /// query's size and display features: the anchor is capped into
    /// the size bounds first (Flutter's `_capOffset` +
    /// `_closestToAnchorPoint`,
    /// `display_feature_sub_screen.dart:103-108,141-153`), so an
    /// infinite anchor selects the bottom-right sub-screen. A query
    /// without splitting features returns the full bounds.
    #[must_use]
    pub fn closest_sub_screen(&self, anchor: Vec2) -> DisplayRect {
        let size = Vec2::new(
            sanitize_dimension(self.size.x),
            sanitize_dimension(self.size.y),
        );
        let wanted = DisplayRect::new(0.0, 0.0, size.x, size.y);
        let anchor = cap_anchor_point(anchor, size);
        let features: Vec<DisplayFeature> = self
            .display_features
            .iter()
            .copied()
            .map(DisplayFeature::sanitized)
            .collect();
        let sub_screens = sub_screens_in_bounds(wanted, &avoid_bounds(&features));
        closest_sub_screen_in(&sub_screens, anchor).unwrap_or(wanted)
    }

    /// Creates a copy adjusted to `sub_screen`, mirroring Flutter's
    /// `removeDisplayFeatures` (`media_query.dart:1202-1238`): the
    /// `padding`/`viewPadding`/`viewInsets` edges facing away from
    /// the sub-screen shrink by the avoided amounts and features
    /// outside the sub-screen are dropped.
    ///
    /// Two documented adaptations of the Flutter original:
    ///
    /// * Out-of-view sub-screens are clamped into [`Self::size`]
    ///   instead of asserting (Flutter asserts in debug builds).
    /// * `padding` is derived here (`max(0, viewPadding -
    ///   viewInsets)`, see the type docs), so the three stored
    ///   groups cannot all match Flutter's independent fields when
    ///   both the view padding and the view insets exceed the cut.
    ///   The derived padding and the view padding follow Flutter
    ///   exactly (the consumers that read them — `SafeArea` and
    ///   `maintainBottomViewPadding`); the view insets absorb the
    ///   difference (`viewInsets' = viewPadding' - padding'`) to
    ///   keep the derived invariant coherent. With no transient
    ///   insets (the foldable norm) all three groups match Flutter.
    ///
    /// A sub-screen coinciding with the full size returns the
    /// (sanitised) value unmodified, like Flutter's early return.
    #[must_use]
    pub fn remove_display_features(self, sub_screen: DisplayRect) -> Self {
        let mut result = self.sanitized();
        let size = result.size;
        let sub = DisplayRect::new(
            sub_screen.left.min(size.x),
            sub_screen.top.min(size.y),
            sub_screen.right.min(size.x),
            sub_screen.bottom.min(size.y),
        );
        if sub == DisplayRect::new(0.0, 0.0, size.x, size.y) {
            return result;
        }
        let padding_before = result.padding();
        let cuts = [sub.left, sub.top, size.x - sub.right, size.y - sub.bottom];
        let before = [
            padding_before.left,
            padding_before.top,
            padding_before.right,
            padding_before.bottom,
        ];
        let basis_edges = inset_edges_mut(&mut result.view_padding);
        let inset_edges = inset_edges_mut(&mut result.view_insets);
        for index in 0..4 {
            let cut = cuts[index];
            let basis = (*basis_edges[index] - cut).max(0.0);
            let padding = (before[index] - cut).max(0.0);
            *inset_edges[index] = basis - padding;
            *basis_edges[index] = basis;
        }
        result
            .display_features
            .retain(|feature| sub.overlaps(feature.bounds));
        result
    }
}

/// Finds the nearest [`MediaQueryData`] at or above `entity` by
/// unwrapping the [`MediaQueryDataComponent`] an ancestor hosts.
///
/// The walk starts at the entity itself and follows [`ChildOf`]
/// upwards for at most [`MAX_MEDIA_QUERY_DEPTH`] links, mirroring
/// `nearest_text_scaler`/`nearest_viewport_context`; `None` means no
/// ancestor carries a component value and the caller uses the
/// [`MediaQueryData`] resource (Flutter's pane/split-screen shadowing
/// of the ambient `MediaQuery`). The returned clone is sanitised, so
/// direct field writes on the component cannot poison readers.
#[must_use]
pub fn nearest_media_query(
    entity: Entity,
    media: &Query<&MediaQueryDataComponent>,
    parents: &Query<&ChildOf>,
) -> Option<MediaQueryData> {
    let mut current = Some(entity);
    for _ in 0..=MAX_MEDIA_QUERY_DEPTH {
        let node = current?;
        if let Ok(value) = media.get(node) {
            return Some(value.0.clone().sanitized());
        }
        current = parents.get(node).ok().map(ChildOf::parent);
    }
    None
}

/// Returns Flutter's `MediaQuery.supportsAnnounceOf(entity)`
/// (`widgets/media_query.dart:2167-2178`).
///
/// The nearest [`MediaQueryDataComponent`] at or above `entity`
/// shadows the global [`MediaQueryData`] resource, exactly like
/// [`nearest_media_query`]; without either the flag is Flutter's
/// default `false`.
///
/// Consumed by the form-validation announcement paths (found-text-input
/// WP-28-1/TXT-09): only the first error of a validation pass is
/// announced, and only while the entity's effective media query
/// supports announcements.
#[must_use]
pub fn supports_announce_for(
    entity: Entity,
    media: Option<&MediaQueryData>,
    components: &Query<&MediaQueryDataComponent>,
    parents: &Query<&ChildOf>,
) -> bool {
    nearest_media_query(entity, components, parents).map_or_else(
        || media.is_some_and(|data| data.supports_announce),
        |nearest| nearest.supports_announce,
    )
}

/// Flattens the legacy safe-area resource into a sanitised
/// quadruple (the `SafeAreaInsets` type doubles as the plain edge
/// quadruple, like the WP-1 projection helpers).
const fn safe_quad(value: &SafeAreaInsets) -> SafeAreaInsets {
    sanitize_insets(*value)
}

/// Flattens the view-padding resource into a sanitised quadruple.
const fn view_padding_quad(value: &ViewPaddingInsets) -> SafeAreaInsets {
    sanitize_insets(SafeAreaInsets::new(
        value.top,
        value.right,
        value.bottom,
        value.left,
    ))
}

/// Flattens the view-insets resource into a sanitised quadruple.
const fn view_insets_quad(value: &ViewInsets) -> SafeAreaInsets {
    sanitize_insets(SafeAreaInsets::new(
        value.top,
        value.right,
        value.bottom,
        value.left,
    ))
}

/// Resolves the WP-1 inset mirrors both syncs share: the basis is
/// `ViewPaddingInsets` while driven, falling back to the legacy
/// [`SafeAreaInsets`] while it is all zero (the rule
/// `sync_safe_area_system` derives from); the transient group is
/// `ViewInsets`. Absent resources yield `None` (preserve current).
///
/// Crate-visible for the `View` wrapper sync
/// ([`crate::layout::sync_view_wrappers_system`]), which derives a
/// bound window's media query through the same mirror rule instead
/// of a second inset derivation.
pub(crate) fn basis_and_transient(
    legacy: Option<&SafeAreaInsets>,
    view_padding: Option<&ViewPaddingInsets>,
    view_insets: Option<&ViewInsets>,
) -> (Option<SafeAreaInsets>, Option<SafeAreaInsets>) {
    let basis = view_padding.map_or_else(
        || legacy.map(safe_quad),
        |view_padding| {
            let quad = view_padding_quad(view_padding);
            if quad == SafeAreaInsets::default() {
                legacy.map(safe_quad)
            } else {
                Some(quad)
            }
        },
    );
    (basis, view_insets.map(view_insets_quad))
}

/// Maintains the [`MediaQueryData`] resource.
///
/// The per-window components are the companion
/// [`sync_media_query_window_components_system`] (the resource and
/// the component wrapper cannot be mutated in one system — Bevy
/// rejects that pairing — so the plugin registers the pair).
///
/// Registered by `UiFoundationPlugin` before `sync_safe_area_system`
/// so the safe-area consumption walk and the media query see the same
/// insets in the same frame.
///
/// * Size/ratio: gated on `Changed<Window>` (the host-override
///   contract: a direct resource write survives until the next real
///   resize). The resource follows the primary window, falling back
///   to the first changed window while no primary exists — a
///   secondary window's resize never rewrites the primary resource.
/// * Insets: mirrored every frame from the WP-1 resources — basis
///   `ViewPaddingInsets`, falling back to the legacy
///   [`SafeAreaInsets`] while the view padding is all zero (the same
///   rule `sync_safe_area_system` derives from), transient group from
///   `ViewInsets`. Absent resources preserve the current values, so
///   headless hosts scheduling the system standalone keep their
///   host-fed fields. The resources are read-only here: the derived
///   padding is never written back into a basis (no shrink loop).
///   Hosts therefore drive insets through those resources (or, in Md3
///   apps, through `Md3ViewportContext`, whose sync maintains them);
///   direct writes to the resource's inset fields are mirrors'
///   outputs and are overwritten by the next sync.
/// * Gesture: `gesture_settings` mirrors [`GestureConfig`] when the
///   resource is present; the per-window components mirror the
///   resource's settings through the same propagation, so per-view
///   slop divergence belongs on a pane component below the window
///   (which the syncs never touch), not on the window component.
/// * `reduce_motion` <-> [`UiMotionConfig::reduced_motion`]:
///   bidirectional through the previous-pair rule of
///   `sync_reduced_motion` (the media-query side wins a same-frame
///   tie). `disable_animations` (the engine flag), `text_scaler`,
///   `system_gesture_insets`, `display_features`,
///   `display_corner_radii`, the text-style overrides, and the
///   platform flags are host-fed and preserved.
///
/// Writes are equality-guarded on the sanitised value, so steady
/// frames produce no change churn.
pub fn sync_media_query_system(
    mut media: ResMut<MediaQueryData>,
    windows: Query<(Entity, &Window), Changed<Window>>,
    primary_windows: Query<Entity, With<PrimaryWindow>>,
    legacy_insets: Option<Res<SafeAreaInsets>>,
    view_padding_res: Option<Res<ViewPaddingInsets>>,
    view_insets_res: Option<Res<ViewInsets>>,
    gesture_config: Option<Res<GestureConfig>>,
    mut motion: Option<ResMut<UiMotionConfig>>,
    mut previous_motion: Local<(bool, bool)>,
) {
    let mut current = (*media).clone().sanitized();

    let (basis, transient) = basis_and_transient(
        legacy_insets.as_deref(),
        view_padding_res.as_deref(),
        view_insets_res.as_deref(),
    );
    if let Some(basis) = basis {
        current.view_padding = basis;
    }
    if let Some(transient) = transient {
        current.view_insets = transient;
    }

    if let Some(config) = gesture_config.as_deref() {
        current.gesture_settings = GestureSettings::from_config(config);
    }
    if let Some(motion) = motion.as_mut() {
        // Run the bridge on a copy: a mutable borrow would mark the
        // config as changed on every frame.
        let mut config = **motion;
        crate::motion::sync_reduced_motion(
            &mut current.reduce_motion,
            &mut config,
            &mut previous_motion,
        );
        if motion.reduced_motion != config.reduced_motion {
            motion.reduced_motion = config.reduced_motion;
        }
    }

    // Size/ratio from the changed windows: the primary window drives
    // the resource; with no primary, the first changed window does.
    let primary_entity = primary_windows.iter().next();
    let mut resource_size: Option<(Vec2, f32)> = None;
    for (entity, window) in windows.iter() {
        let drives_resource =
            primary_entity.map_or_else(|| resource_size.is_none(), |primary| primary == entity);
        if drives_resource {
            resource_size = Some((
                Vec2::new(
                    sanitize_dimension(window.width()),
                    sanitize_dimension(window.height()),
                ),
                sanitize_device_pixel_ratio(window.scale_factor()),
            ));
        }
    }
    if let Some((size, device_pixel_ratio)) = resource_size {
        current.size = size;
        current.device_pixel_ratio = device_pixel_ratio;
    }

    if *media != current {
        *media = current;
    }
}

/// Returns `true` when any mirror field of `current` differs from
/// `previous`: every field except the per-window geometry (`size`,
/// `device_pixel_ratio`), which each window component derives from
/// its own `Window`. The inset groups travel with the mirror fields
/// so a host driving the resource insets directly (no WP-1 resource)
/// still refreshes the per-window components; when the WP-1 mirrors
/// are present they overwrite the component insets after the copy.
fn mirror_fields_differ(previous: &MediaQueryData, current: &MediaQueryData) -> bool {
    previous.view_padding != current.view_padding
        || previous.view_insets != current.view_insets
        || previous.system_gesture_insets != current.system_gesture_insets
        || previous.text_scaler != current.text_scaler
        || previous.gesture_settings != current.gesture_settings
        || previous.platform_brightness != current.platform_brightness
        || previous.disable_animations != current.disable_animations
        || previous.accessible_navigation != current.accessible_navigation
        || previous.invert_colors != current.invert_colors
        || previous.high_contrast != current.high_contrast
        || previous.on_off_switch_labels != current.on_off_switch_labels
        || previous.bold_text != current.bold_text
        || previous.supports_announce != current.supports_announce
        || previous.always_use_24_hour_format != current.always_use_24_hour_format
        || previous.navigation_mode != current.navigation_mode
        || previous.display_features != current.display_features
        || previous.display_corner_radii != current.display_corner_radii
        || previous.reduce_motion != current.reduce_motion
        || previous.supports_showing_system_context_menu
            != current.supports_showing_system_context_menu
        || previous.line_height_scale_factor_override != current.line_height_scale_factor_override
        || previous.letter_spacing_override != current.letter_spacing_override
        || previous.word_spacing_override != current.word_spacing_override
        || previous.paragraph_spacing_override != current.paragraph_spacing_override
}

/// Previous mirror state of [`sync_media_query_window_components_system`]:
/// the sanitised resource the components were last seeded/refreshed
/// from plus the WP-1 basis/transient pair applied then (the
/// anti-loop tracker: the sync's own writes never re-trigger it).
#[doc(hidden)]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MediaQueryMirror {
    initialized: bool,
    resource: MediaQueryData,
    basis: Option<SafeAreaInsets>,
    transient: Option<SafeAreaInsets>,
}

/// Maintains the per-window [`MediaQueryDataComponent`]s.
///
/// Every `Changed<Window>` refreshes that window entity's component
/// from its own logical size/ratio plus the WP-1 inset mirrors,
/// inserting the component on first sight (the WP-4 multi-window
/// pattern — `nearest_media_query` then resolves a window's subtree
/// value from its window entity), mirroring Flutter's per-view
/// `MediaQueryData.fromView` (`media_query.dart:324-375`): every view
/// carries the platform-fed fields (text scaler, brightness,
/// gesture settings, display features, corner radii, flags), not
/// just size/ratio.
///
/// Mirror fields (everything except size/ratio) are seeded from the
/// [`MediaQueryData`] resource when a component is created and
/// refreshed onto *every* window component whenever they change on
/// the resource (tracked against a [`MediaQueryMirror`] snapshot),
/// so a secondary window never shadows a host-driven resource
/// scaler/brightness with creation-time defaults — the precondition
/// for the `nearest_media_query` consumers (safe area, text) to read
/// window components safely. A hand edit of a window component's
/// mirror fields therefore survives only until the resource field
/// next changes; per-subtree divergence belongs on a pane component
/// below the window, which this sync never touches. Without the
/// resource (standalone scheduling) components seed from the
/// defaults and keep their existing fields across refreshes.
/// Registered by `UiFoundationPlugin` chained directly after
/// [`sync_media_query_system`]; hosts scheduling the resource sync
/// standalone get the resource only.
pub fn sync_media_query_window_components_system(
    mut commands: Commands,
    windows: Query<(Entity, &Window), Changed<Window>>,
    all_windows: Query<(Entity, &Window)>,
    mut window_media: Query<&mut MediaQueryDataComponent>,
    media: Option<Res<MediaQueryData>>,
    legacy_insets: Option<Res<SafeAreaInsets>>,
    view_padding_res: Option<Res<ViewPaddingInsets>>,
    view_insets_res: Option<Res<ViewInsets>>,
    mut previous: Local<MediaQueryMirror>,
) {
    let (basis, transient) = basis_and_transient(
        legacy_insets.as_deref(),
        view_padding_res.as_deref(),
        view_insets_res.as_deref(),
    );
    let resource = media.as_deref().map(|media| media.clone().sanitized());
    let mirror_dirty = resource.as_ref().is_some_and(|current| {
        !previous.initialized
            || mirror_fields_differ(&previous.resource, current)
            || previous.basis != basis
            || previous.transient != transient
    });

    // Collect first: `window_media` is mutated below. A mirror
    // refresh targets every window, a resize only the changed one.
    let mut targets: Vec<(Entity, Vec2, f32)> = windows
        .iter()
        .map(|(entity, window)| {
            (
                entity,
                Vec2::new(
                    sanitize_dimension(window.width()),
                    sanitize_dimension(window.height()),
                ),
                sanitize_device_pixel_ratio(window.scale_factor()),
            )
        })
        .collect();
    if mirror_dirty {
        for (entity, window) in all_windows.iter() {
            if targets.iter().all(|(known, ..)| *known != entity) {
                targets.push((
                    entity,
                    Vec2::new(
                        sanitize_dimension(window.width()),
                        sanitize_dimension(window.height()),
                    ),
                    sanitize_device_pixel_ratio(window.scale_factor()),
                ));
            }
        }
    }

    for (entity, size, device_pixel_ratio) in targets {
        let existing = window_media
            .get(entity)
            .ok()
            .map(|existing| existing.0.clone());
        let is_new = existing.is_none();
        let mut component = if (is_new || mirror_dirty)
            && let Some(resource) = &resource
        {
            resource.clone()
        } else {
            existing.unwrap_or_default()
        };
        component.size = size;
        component.device_pixel_ratio = device_pixel_ratio;
        if let Some(basis) = basis {
            component.view_padding = basis;
        }
        if let Some(transient) = transient {
            component.view_insets = transient;
        }
        let component = MediaQueryDataComponent(component.sanitized());
        match window_media.get_mut(entity) {
            Ok(mut existing) => {
                if *existing != component {
                    *existing = component;
                }
            }
            Err(_) => {
                commands.entity(entity).insert(component);
            }
        }
    }

    match resource {
        Some(resource) => {
            *previous = MediaQueryMirror {
                initialized: true,
                resource,
                basis,
                transient,
            };
        }
        None => {
            previous.initialized = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        DisplayCornerRadii, DisplayFeature, DisplayRect, GestureSettings, MAX_MEDIA_QUERY_DEPTH,
        MediaQueryData, MediaQueryDataComponent, MediaQueryOrientation, NavigationMode,
        PlatformBrightness, basis_and_transient, nearest_media_query, sanitize_text_scaler,
        sync_media_query_system, sync_media_query_window_components_system,
    };
    use crate::display::TextScaler;
    use crate::input::GestureConfig;
    use crate::layout::{SafeAreaInsets, UiRect, ViewInsets, ViewPaddingInsets};
    use crate::motion::UiMotionConfig;
    use crate::{DisplayFeatureState, DisplayFeatureType};
    use bevy::app::{App, Update};
    use bevy::ecs::hierarchy::ChildOf;
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::prelude::MinimalPlugins;
    use bevy::ui::Node;
    use bevy::window::{PrimaryWindow, Window};
    use std::sync::{Arc, Mutex};

    fn test_window(logical_width: f32, logical_height: f32, scale_factor: f32) -> Window {
        let mut window = Window::default();
        window.resolution.set_scale_factor(scale_factor);
        window.resolution.set(logical_width, logical_height);
        window
    }

    fn resize_window(app: &mut App, entity: bevy::ecs::entity::Entity, width: f32, height: f32) {
        if let Some(mut window) = app.world_mut().get_mut::<Window>(entity) {
            window.resolution.set(width, height);
        }
    }

    fn media_app() -> App {
        let mut app = App::new();
        app.insert_resource(MediaQueryData::default())
            .insert_resource(SafeAreaInsets::default())
            .insert_resource(ViewPaddingInsets::default())
            .insert_resource(ViewInsets::default())
            .insert_resource(GestureConfig::default())
            .insert_resource(UiMotionConfig::default())
            .add_systems(
                Update,
                (
                    sync_media_query_system,
                    sync_media_query_window_components_system,
                )
                    .chain(),
            );
        app
    }

    fn resource(app: &App) -> MediaQueryData {
        app.world().resource::<MediaQueryData>().clone()
    }

    #[test]
    fn defaults_match_flutter() {
        // Flutter `MediaQueryData()` (`media_query.dart:214-238`):
        // zero size, ratio 1.0, zero insets, light brightness,
        // traditional navigation, every flag false, and
        // `DeviceGestureSettings(touchSlop: kTouchSlop)` at 18dp.
        let data = MediaQueryData::default();
        assert_eq!(data.size, bevy::math::Vec2::ZERO);
        assert_eq!(data.device_pixel_ratio, 1.0);
        assert_eq!(data.view_padding, SafeAreaInsets::default());
        assert_eq!(data.view_insets, SafeAreaInsets::default());
        assert_eq!(data.system_gesture_insets, SafeAreaInsets::default());
        assert_eq!(data.text_scaler, TextScaler::linear(1.0));
        assert_eq!(data.gesture_settings, GestureSettings::new(18.0));
        assert_eq!(data.gesture_settings.touch_slop_dp, 18.0);
        assert_eq!(data.platform_brightness, PlatformBrightness::Light);
        assert!(!data.disable_animations);
        assert!(!data.accessible_navigation);
        assert!(!data.invert_colors);
        assert!(!data.high_contrast);
        assert!(!data.on_off_switch_labels);
        assert!(!data.bold_text);
        assert!(!data.supports_announce);
        assert!(!data.always_use_24_hour_format);
        assert_eq!(data.navigation_mode, NavigationMode::Traditional);
        assert_eq!(data.display_features, Vec::new());
        assert_eq!(data.display_corner_radii, None);
        assert!(!data.reduce_motion);
        assert!(!data.supports_showing_system_context_menu);
        assert_eq!(data.line_height_scale_factor_override, None);
        assert_eq!(data.letter_spacing_override, None);
        assert_eq!(data.word_spacing_override, None);
        assert_eq!(data.paragraph_spacing_override, None);
        assert_eq!(data.padding(), SafeAreaInsets::default());
        assert_eq!(data.orientation(), MediaQueryOrientation::Portrait);
        assert_eq!(MAX_MEDIA_QUERY_DEPTH, 64);
    }

    #[test]
    fn orientation_square_is_portrait_like_flutter() {
        // Flutter `orientation` getter (`media_query.dart:913-915`):
        // landscape iff width > height; a square is portrait.
        assert_eq!(
            MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 2.0).orientation(),
            MediaQueryOrientation::Landscape
        );
        assert_eq!(
            MediaQueryData::new(bevy::math::Vec2::new(600.0, 800.0), 1.0).orientation(),
            MediaQueryOrientation::Portrait
        );
        assert_eq!(
            MediaQueryData::new(bevy::math::Vec2::new(600.0, 600.0), 1.0).orientation(),
            MediaQueryOrientation::Portrait
        );
    }

    #[test]
    fn padding_derives_view_padding_minus_view_insets() {
        // Flutter padding derivation (`media_query.dart:160-165`):
        // `max(0, viewPadding - viewInsets)` per edge — the 300dp
        // keyboard collapses only the bottom edge.
        let data = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(4.0, 0.0, 300.0, 12.0));
        assert_eq!(data.padding(), SafeAreaInsets::new(20.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn sanitization_repairs_corrupt_fields() {
        // Non-finite size collapses to 0 and a corrupt ratio to 1.0
        // (the WP-1 neighbour rule); direct field writes are repaired
        // by `sanitized()` on read.
        let data = MediaQueryData::new(bevy::math::Vec2::new(f32::NAN, -5.0), f32::INFINITY);
        assert_eq!(data.size, bevy::math::Vec2::ZERO);
        assert_eq!(data.device_pixel_ratio, 1.0);

        let mut corrupt = MediaQueryData::default();
        corrupt.size.x = f32::NAN;
        corrupt.device_pixel_ratio = 0.0;
        corrupt.view_padding.bottom = -34.0;
        corrupt.gesture_settings.touch_slop_dp = f32::NAN;
        let repaired = corrupt.sanitized();
        assert_eq!(repaired.size.x, 0.0);
        assert_eq!(repaired.device_pixel_ratio, 1.0);
        assert_eq!(repaired.view_padding.bottom, 0.0);
        assert_eq!(repaired.gesture_settings.touch_slop_dp, 18.0);

        // Gesture sanitisation mirrors `compute_slops`: 0.0 is a
        // legal slop, non-finite/negative falls back to kTouchSlop.
        assert_eq!(GestureSettings::new(0.0).touch_slop_dp, 0.0);
        assert_eq!(GestureSettings::new(24.0).touch_slop_dp, 24.0);
        assert_eq!(GestureSettings::new(-1.0).touch_slop_dp, 18.0);
        assert_eq!(GestureSettings::new(f32::NAN).touch_slop_dp, 18.0);

        // Display features sanitise per feature (a cutout's posture
        // is forced back to unknown), radii clamp to >= 0, and a
        // non-finite or negative line-height override collapses to None
        // while a finite negative spacing survives.
        let display_corrupt = MediaQueryData {
            display_features: vec![DisplayFeature {
                bounds: DisplayRect::new(100.0, 0.0, 50.0, 100.0),
                feature_type: DisplayFeatureType::Cutout,
                state: DisplayFeatureState::PostureFlat,
            }],
            display_corner_radii: Some(DisplayCornerRadii {
                top_left: -4.0,
                top_right: 8.0,
                bottom_right: f32::NAN,
                bottom_left: 0.0,
            }),
            line_height_scale_factor_override: Some(f32::INFINITY),
            letter_spacing_override: Some(-0.5),
            ..MediaQueryData::default()
        };
        let display_repaired = display_corrupt.sanitized();
        assert_eq!(
            display_repaired.display_features,
            vec![DisplayFeature::new(
                DisplayRect::new(100.0, 0.0, 100.0, 100.0),
                DisplayFeatureType::Cutout,
                DisplayFeatureState::Unknown,
            )]
        );
        assert_eq!(
            display_repaired.display_corner_radii,
            Some(DisplayCornerRadii::new(0.0, 8.0, 0.0, 0.0))
        );
        assert_eq!(display_repaired.line_height_scale_factor_override, None);
        assert_eq!(display_repaired.letter_spacing_override, Some(-0.5));

        let corrupt_overrides = MediaQueryData {
            line_height_scale_factor_override: Some(-1.0),
            letter_spacing_override: Some(f32::NAN),
            word_spacing_override: Some(-2.5),
            ..MediaQueryData::default()
        };
        let repaired_overrides = corrupt_overrides.sanitized();
        assert_eq!(repaired_overrides.line_height_scale_factor_override, None);
        assert_eq!(repaired_overrides.letter_spacing_override, None);
        assert_eq!(repaired_overrides.word_spacing_override, Some(-2.5));
        let kept = MediaQueryData::default()
            .with_line_height_scale_factor_override(Some(1.5))
            .with_letter_spacing_override(Some(0.25))
            .with_word_spacing_override(Some(3.0));
        assert_eq!(kept.line_height_scale_factor_override, Some(1.5));
        assert_eq!(kept.letter_spacing_override, Some(0.25));
        assert_eq!(kept.word_spacing_override, Some(3.0));

        // Text scaler sanitisation rebuilds through the constructors.
        assert_eq!(
            sanitize_text_scaler(TextScaler::Linear(f32::NAN)),
            TextScaler::linear(1.0)
        );
        assert_eq!(
            sanitize_text_scaler(TextScaler::clamped(0.5, 1.5, TextScaler::Linear(f32::NAN))),
            TextScaler::clamped(0.5, 1.5, TextScaler::linear(1.0))
        );
    }

    #[test]
    fn remove_padding_bottom_keeps_residual_view_padding() {
        // A7 data regression: derived padding bottom is 0 (keyboard
        // 300dp against a 34dp view padding); Flutter `removePadding`
        // (`media_query.dart:1101-1106`) reduces the view padding by
        // the *padding* amount (0), so the residual stays 34.
        let keyboard = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        assert_eq!(keyboard.padding().bottom, 0.0);
        let removed = keyboard.clone().remove_padding(UiRect {
            left: false,
            right: false,
            top: false,
            bottom: true,
        });
        assert_eq!(removed.view_padding.bottom, 34.0);
        assert_eq!(removed.padding().bottom, 0.0);
        assert_eq!(removed.view_insets.bottom, 300.0);

        // Without the keyboard the derived padding is the full 34dp,
        // so removing it consumes the basis: residual 0.
        let plain =
            MediaQueryData::default().with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0));
        let removed_plain = plain.remove_padding(UiRect {
            left: false,
            right: false,
            top: false,
            bottom: true,
        });
        assert_eq!(removed_plain.view_padding.bottom, 0.0);
        assert_eq!(removed_plain.padding().bottom, 0.0);

        // No flags: Flutter returns the value unmodified.
        let untouched = keyboard.clone().remove_padding(UiRect::all(false));
        assert_eq!(untouched, keyboard.sanitized());
    }

    #[test]
    fn remove_view_insets_matches_flutter_arithmetic() {
        // Flutter `removeViewInsets` (`media_query.dart:1123-1158`):
        // viewPadding drops by the view-inset amount per removed
        // edge, the transient inset zeroes, derived padding is
        // unchanged on those edges.
        let data = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(4.0, 0.0, 300.0, 12.0));
        let removed = data.remove_view_insets(UiRect {
            left: true,
            right: false,
            top: false,
            bottom: true,
        });
        // bottom: max(0, 34-300)=0, left: max(0, 12-12)=0.
        assert_eq!(
            removed.view_padding,
            SafeAreaInsets::new(24.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(removed.view_insets, SafeAreaInsets::new(4.0, 0.0, 0.0, 0.0));
        assert_eq!(removed.padding(), SafeAreaInsets::new(20.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn remove_view_padding_zeroes_basis_and_derived_padding() {
        // Flutter `removeViewPadding` (`media_query.dart:1161-1198`):
        // padding and viewPadding zero on the removed edge, view
        // insets untouched.
        let data = MediaQueryData::default()
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 12.0))
            .with_view_insets(SafeAreaInsets::new(4.0, 0.0, 300.0, 12.0));
        let removed = data.remove_view_padding(UiRect {
            left: false,
            right: false,
            top: true,
            bottom: false,
        });
        assert_eq!(removed.view_padding.top, 0.0);
        assert_eq!(removed.padding().top, 0.0);
        assert_eq!(removed.view_insets.top, 4.0);
        assert_eq!(removed.view_padding.bottom, 34.0);
        assert_eq!(removed.padding().bottom, 0.0);
    }

    #[test]
    fn remove_display_features_matches_flutter_surgery() {
        // Flutter `removeDisplayFeatures` (`media_query.dart:1202-1238`):
        // edges facing away from the sub-screen shrink by the
        // avoided amounts; features outside the sub-screen drop.
        // Sizes/values mirror the Flutter sub-screen tests'
        // 800x600 view with the 390..410 hinge.
        let hinge = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let left_cutout = DisplayFeature::new(
            DisplayRect::new(100.0, 10.0, 150.0, 60.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::Unknown,
        );
        let right_cutout = DisplayFeature::new(
            DisplayRect::new(500.0, 10.0, 560.0, 60.0),
            DisplayFeatureType::Cutout,
            DisplayFeatureState::Unknown,
        );
        let data = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 1.0)
            .with_view_padding(SafeAreaInsets::new(24.0, 10.0, 34.0, 12.0))
            .with_display_features(vec![hinge, left_cutout, right_cutout]);

        // Right sub-screen: the left cut (410) zeroes the left
        // padding side; the hinge itself only touches the
        // sub-screen edge (410 == 410) so it drops with the left
        // cutout, while the right cutout survives.
        let right = data
            .clone()
            .remove_display_features(DisplayRect::new(410.0, 0.0, 800.0, 600.0));
        assert_eq!(right.padding(), SafeAreaInsets::new(24.0, 10.0, 34.0, 0.0));
        assert_eq!(
            right.view_padding,
            SafeAreaInsets::new(24.0, 10.0, 34.0, 0.0)
        );
        assert_eq!(right.view_insets, SafeAreaInsets::default());
        assert_eq!(right.display_features, vec![right_cutout]);

        // Right/bottom cuts relative to the sub-screen: a 700x500
        // sub-screen avoids 100 on both far edges, zeroing the
        // 10dp right and 34dp bottom padding sides.
        let corner = data
            .clone()
            .remove_display_features(DisplayRect::new(0.0, 0.0, 700.0, 500.0));
        assert_eq!(corner.padding(), SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0));
        assert_eq!(
            corner.view_padding,
            SafeAreaInsets::new(24.0, 0.0, 0.0, 12.0)
        );

        // Full-size sub-screen (also via clamping an oversized
        // one) returns the value unmodified — Flutter's early
        // return (`media_query.dart:1213-1216`).
        let full = data
            .clone()
            .remove_display_features(DisplayRect::new(0.0, 0.0, 800.0, 600.0));
        assert_eq!(full, data.clone().sanitized());
        let clamped_full = data
            .clone()
            .remove_display_features(DisplayRect::new(0.0, 0.0, 900.0, 700.0));
        assert_eq!(clamped_full, data.clone().sanitized());

        // Out-of-view sub-screens clamp instead of asserting: only
        // the 700..800 strip remains and no feature overlaps it.
        let strip = data.remove_display_features(DisplayRect::new(700.0, 0.0, 900.0, 700.0));
        assert_eq!(strip.padding(), SafeAreaInsets::new(24.0, 10.0, 34.0, 0.0));
        assert_eq!(strip.display_features, Vec::new());
    }

    #[test]
    fn remove_display_features_keeps_derived_padding_coherent() {
        // Under the derived-`padding` invariant the derived
        // padding and the view padding follow Flutter exactly;
        // the view insets absorb the difference (see the method
        // docs). With a 300dp keyboard against a 34dp view
        // padding, a 100dp bottom cut zeroes the basis and the
        // derived padding stays 0 (Flutter's stored fields would
        // keep viewInsets at 200 — incoherent by construction).
        let keyboard = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 1.0)
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0));
        let cut = keyboard.remove_display_features(DisplayRect::new(0.0, 0.0, 800.0, 500.0));
        assert_eq!(cut.view_padding.bottom, 0.0);
        assert_eq!(cut.padding().bottom, 0.0);
        assert_eq!(cut.view_insets.bottom, 0.0);

        // Partial left cut with both groups positive: padding
        // 70 -> 50 and viewPadding 100 -> 80 exactly like
        // Flutter; viewInsets stay 30 (80 - 50) instead of
        // Flutter's stored 10, keeping `padding == vp - vi`.
        let both = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 1.0)
            .with_view_padding(SafeAreaInsets::new(0.0, 0.0, 0.0, 100.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 0.0, 30.0));
        assert_eq!(both.padding().left, 70.0);
        let cut = both.remove_display_features(DisplayRect::new(20.0, 0.0, 800.0, 600.0));
        assert_eq!(cut.padding().left, 50.0);
        assert_eq!(cut.view_padding.left, 80.0);
        assert_eq!(cut.view_insets.left, 30.0);
    }

    #[test]
    fn closest_sub_screen_method_caps_the_anchor() {
        // The method caps the anchor like Flutter's build
        // (`display_feature_sub_screen.dart:103-108`): an infinite
        // anchor lands bottom-right, (600, 300) inside the right
        // screen picks it (`display_feature_sub_screen_test.dart:51-63`).
        let hinge = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let data = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 1.0)
            .with_display_features(vec![hinge]);
        assert_eq!(
            data.closest_sub_screen(bevy::math::Vec2::new(600.0, 300.0)),
            DisplayRect::new(410.0, 0.0, 800.0, 600.0)
        );
        assert_eq!(
            data.closest_sub_screen(bevy::math::Vec2::new(f32::INFINITY, f32::INFINITY)),
            DisplayRect::new(410.0, 0.0, 800.0, 600.0)
        );
        assert_eq!(
            data.closest_sub_screen(bevy::math::Vec2::ZERO),
            DisplayRect::new(0.0, 0.0, 390.0, 600.0)
        );
        // No splitting features: the full bounds win.
        let plain = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 1.0);
        assert_eq!(
            plain.closest_sub_screen(bevy::math::Vec2::new(600.0, 300.0)),
            DisplayRect::new(0.0, 0.0, 800.0, 600.0)
        );
    }

    #[test]
    fn display_and_override_builders_round_trip() {
        // The WP-9/ADAPT-01 fields follow the `copyWith` contract:
        // each builder overwrites exactly its own field, and the
        // `apply_*` pair mirrors Flutter's
        // `applyTextStyleOverrides`/`applyDisplayCornerRadii`.
        let feature = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let radii = DisplayCornerRadii::new(12.0, 24.0, 36.0, 48.0);
        let base = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 2.0);
        let changed = base
            .clone()
            .with_display_features(vec![feature])
            .with_display_corner_radii(Some(radii))
            .with_reduce_motion(true)
            .with_supports_showing_system_context_menu(true)
            .with_line_height_scale_factor_override(Some(1.5))
            .with_letter_spacing_override(Some(-0.25));
        assert_eq!(changed.display_features, vec![feature]);
        assert_eq!(changed.display_corner_radii, Some(radii));
        assert!(changed.reduce_motion);
        assert!(changed.supports_showing_system_context_menu);
        assert_eq!(changed.line_height_scale_factor_override, Some(1.5));
        assert_eq!(changed.letter_spacing_override, Some(-0.25));
        assert_eq!(changed.word_spacing_override, None);
        assert_eq!(changed.size, base.size);
        assert_eq!(changed.device_pixel_ratio, 2.0);

        // `applyTextStyleOverrides` overwrites all four at once,
        // clearing with None; NaN collapses to None.
        let applied =
            changed
                .clone()
                .apply_text_style_overrides(None, Some(0.5), Some(f32::NAN), Some(2.0));
        assert_eq!(applied.line_height_scale_factor_override, None);
        assert_eq!(applied.letter_spacing_override, Some(0.5));
        assert_eq!(applied.word_spacing_override, None);
        assert_eq!(applied.paragraph_spacing_override, Some(2.0));
        assert_eq!(applied.display_features, changed.display_features);

        // `applyDisplayCornerRadii(None)` clears only the radii.
        let cleared = applied.apply_display_corner_radii(None);
        assert_eq!(cleared.display_corner_radii, None);
        assert_eq!(cleared.display_features, changed.display_features);
        assert_eq!(
            cleared
                .with_display_corner_radii(Some(radii))
                .display_corner_radii,
            Some(radii)
        );
    }

    #[test]
    fn with_builders_overwrite_only_their_field() {
        // The `copyWith` contract (`media_query.dart:922`): each
        // `with_*` replaces exactly its own field.
        let base = MediaQueryData::new(bevy::math::Vec2::new(800.0, 600.0), 2.0)
            .with_view_padding(SafeAreaInsets::new(24.0, 0.0, 34.0, 0.0))
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 20.0, 0.0))
            .with_platform_brightness(PlatformBrightness::Dark)
            .with_navigation_mode(NavigationMode::Directional);
        let changed = base
            .clone()
            .with_size(bevy::math::Vec2::new(1024.0, 768.0))
            .with_high_contrast(true)
            .with_touch_slop_dp(24.0);
        assert_eq!(changed.size, bevy::math::Vec2::new(1024.0, 768.0));
        assert_eq!(changed.device_pixel_ratio, 2.0);
        assert_eq!(changed.view_padding, base.view_padding);
        assert_eq!(changed.view_insets, base.view_insets);
        assert_eq!(changed.platform_brightness, PlatformBrightness::Dark);
        assert_eq!(changed.navigation_mode, NavigationMode::Directional);
        assert!(changed.high_contrast);
        assert!(!changed.bold_text);
        assert_eq!(changed.gesture_settings.touch_slop_dp, 24.0);
        assert_eq!(changed.text_scaler, base.text_scaler);

        // `with_padding` is `copyWith(padding:)` under the derived
        // invariant: basis = padding + view_insets.
        let padded = MediaQueryData::default()
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 20.0, 0.0))
            .with_padding(SafeAreaInsets::new(10.0, 0.0, 14.0, 0.0));
        assert_eq!(padded.padding(), SafeAreaInsets::new(10.0, 0.0, 14.0, 0.0));
        assert_eq!(padded.view_padding.bottom, 34.0);

        // Every flag builder round-trips.
        let flagged = MediaQueryData::default()
            .with_disable_animations(true)
            .with_accessible_navigation(true)
            .with_invert_colors(true)
            .with_on_off_switch_labels(true)
            .with_bold_text(true)
            .with_supports_announce(true)
            .with_always_use_24_hour_format(true)
            .with_navigation_mode(NavigationMode::Touch)
            .with_system_gesture_insets(SafeAreaInsets::new(0.0, 0.0, 12.0, 0.0));
        assert!(flagged.disable_animations);
        assert!(flagged.accessible_navigation);
        assert!(flagged.invert_colors);
        assert!(flagged.on_off_switch_labels);
        assert!(flagged.bold_text);
        assert!(flagged.supports_announce);
        assert!(flagged.always_use_24_hour_format);
        assert_eq!(flagged.navigation_mode, NavigationMode::Touch);
        assert_eq!(flagged.system_gesture_insets.bottom, 12.0);
        assert!(flagged.platform_brightness.is_light());
        assert!(PlatformBrightness::Dark.is_dark());
        assert!(NavigationMode::Touch.is_touch());
    }

    #[test]
    fn window_sync_writes_resource_and_per_window_components() {
        // Flutter `MediaQueryData.fromView` (`media_query.dart:325-326`):
        // logical size = physical / ratio per view; the resource is
        // the primary window, every window carries its own component.
        let mut app = media_app();
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        app.update();

        let data = resource(&app);
        assert_eq!(data.size, bevy::math::Vec2::new(800.0, 600.0));
        assert_eq!(data.device_pixel_ratio, 2.0);
        assert_eq!(data.orientation(), MediaQueryOrientation::Landscape);

        let primary_data = app
            .world()
            .get::<MediaQueryDataComponent>(primary)
            .map(|c| c.0.clone());
        let secondary_data = app
            .world()
            .get::<MediaQueryDataComponent>(secondary)
            .map(|c| c.0.clone());
        assert_eq!(
            primary_data.map(|d| d.size),
            Some(bevy::math::Vec2::new(800.0, 600.0))
        );
        assert_eq!(
            secondary_data.map(|d| (d.size, d.device_pixel_ratio)),
            Some((bevy::math::Vec2::new(400.0, 300.0), 1.0))
        );

        // Resizing only the secondary updates its component, never
        // the primary resource.
        resize_window(&mut app, secondary, 500.0, 350.0);
        app.update();
        assert_eq!(resource(&app).size, bevy::math::Vec2::new(800.0, 600.0));
        let secondary_data = app
            .world()
            .get::<MediaQueryDataComponent>(secondary)
            .map(|c| c.0.clone());
        assert_eq!(
            secondary_data.map(|d| d.size),
            Some(bevy::math::Vec2::new(500.0, 350.0))
        );

        // Resizing the primary moves the resource.
        resize_window(&mut app, primary, 1024.0, 600.0);
        app.update();
        assert_eq!(resource(&app).size, bevy::math::Vec2::new(1024.0, 600.0));
    }

    #[test]
    fn window_components_seed_and_refresh_host_fed_resource_fields() {
        // ADAPT-04 (Flutter `MediaQueryData.fromView`,
        // `media_query.dart:324-375`): every view carries the
        // platform-fed fields, so a window component seeded from the
        // resource must not shadow a host-driven scaler/brightness/
        // gesture/features with creation-time defaults.
        let hinge = DisplayFeature::new(
            DisplayRect::new(390.0, 0.0, 410.0, 600.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::Unknown,
        );
        let mut app = media_app();
        {
            let mut media = app.world_mut().resource_mut::<MediaQueryData>();
            media.text_scaler = TextScaler::linear(2.0);
            media.platform_brightness = PlatformBrightness::Dark;
            media.display_features = vec![hinge];
            media.system_gesture_insets = SafeAreaInsets::new(0.0, 0.0, 12.0, 0.0);
        }
        app.world_mut()
            .resource_mut::<GestureConfig>()
            .set_touch_slop_dp(24.0);
        let primary = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        let secondary = app.world_mut().spawn(test_window(400.0, 300.0, 1.0)).id();
        app.update();

        for entity in [primary, secondary] {
            let component = app
                .world()
                .get::<MediaQueryDataComponent>(entity)
                .map_or_default(|c| c.0.clone());
            assert_eq!(component.text_scaler, TextScaler::linear(2.0));
            assert_eq!(component.platform_brightness, PlatformBrightness::Dark);
            assert_eq!(component.gesture_settings.touch_slop_dp, 24.0);
            assert_eq!(component.display_features, vec![hinge]);
            assert_eq!(component.system_gesture_insets.bottom, 12.0);
        }
        assert_eq!(
            app.world()
                .get::<MediaQueryDataComponent>(secondary)
                .map(|c| c.0.size),
            Some(bevy::math::Vec2::new(400.0, 300.0)),
            "per-window geometry stays the window's own"
        );

        // A resource change with no window resize refreshes every
        // window component's mirror fields.
        {
            let mut media = app.world_mut().resource_mut::<MediaQueryData>();
            media.text_scaler = TextScaler::linear(3.0);
            media.platform_brightness = PlatformBrightness::Light;
        }
        app.update();
        for entity in [primary, secondary] {
            let component = app.world().get::<MediaQueryDataComponent>(entity);
            assert_eq!(
                component.map(|c| c.text_scaler.clone()),
                Some(TextScaler::linear(3.0)),
                "the resource scaler reached every window component"
            );
            assert_eq!(
                component.map(|c| c.platform_brightness),
                Some(PlatformBrightness::Light)
            );
        }

        // A hand edit of one window component survives untouched
        // frames (no resize, no resource change) and is overwritten
        // by the next resource change to the same group.
        if let Some(mut component) = app
            .world_mut()
            .get_mut::<MediaQueryDataComponent>(secondary)
        {
            component.0.text_scaler = TextScaler::linear(9.0);
        }
        app.update();
        assert_eq!(
            app.world()
                .get::<MediaQueryDataComponent>(secondary)
                .map(|c| c.0.text_scaler.clone()),
            Some(TextScaler::linear(9.0))
        );
        app.world_mut().resource_mut::<MediaQueryData>().text_scaler = TextScaler::linear(1.5);
        app.update();
        assert_eq!(
            app.world()
                .get::<MediaQueryDataComponent>(secondary)
                .map(|c| c.0.text_scaler.clone()),
            Some(TextScaler::linear(1.5)),
            "the next resource change re-mirrors the window component"
        );
    }

    #[test]
    fn no_primary_window_falls_back_to_the_first_window() {
        let mut app = media_app();
        let only = app.world_mut().spawn(test_window(640.0, 480.0, 1.0)).id();
        app.update();
        assert_eq!(resource(&app).size, bevy::math::Vec2::new(640.0, 480.0));
        assert!(
            app.world().get::<MediaQueryDataComponent>(only).is_some(),
            "the only window carries its component"
        );
    }

    #[test]
    fn pane_component_shadows_the_resource_in_the_nearest_walk() {
        let mut app = App::new();
        let pane_data = MediaQueryData::new(bevy::math::Vec2::new(400.0, 800.0), 1.0);
        let pane = app
            .world_mut()
            .spawn(MediaQueryDataComponent(pane_data.clone()))
            .id();
        let child = publish_child(&mut app, pane);
        let orphan = app.world_mut().spawn_empty().id();
        let found: Arc<Mutex<Vec<Option<MediaQueryData>>>> = Arc::new(Mutex::new(Vec::new()));
        let found_in_system = Arc::clone(&found);
        app.add_systems(
            Update,
            move |media: bevy::ecs::system::Query<&MediaQueryDataComponent>,
                  parents: bevy::ecs::system::Query<&ChildOf>| {
                let mut found = found_in_system
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                found.push(nearest_media_query(child, &media, &parents));
                found.push(nearest_media_query(orphan, &media, &parents));
                found.push(nearest_media_query(pane, &media, &parents));
            },
        );
        app.update();
        let found = found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert_eq!(found[0], Some(pane_data));
        assert_eq!(found[1], None);
        assert_eq!(
            found[2].as_ref().map(|d| d.size),
            Some(bevy::math::Vec2::new(400.0, 800.0))
        );
    }

    fn publish_child(
        app: &mut App,
        parent: bevy::ecs::entity::Entity,
    ) -> bevy::ecs::entity::Entity {
        app.world_mut().spawn(ChildOf(parent)).id()
    }

    #[test]
    fn keyboard_cycle_over_wp1_resources_is_stable() {
        // The WP-1 resources drive the mirror: basis 34dp, keyboard
        // 300dp — derived padding collapses to 0, the basis survives
        // every frame (no shrink loop with `sync_safe_area_system`),
        // and closing the keyboard restores the full padding.
        let mut app = media_app();
        app.add_systems(Update, crate::layout::sync_safe_area_system);
        app.insert_resource(ViewPaddingInsets::new(0.0, 0.0, 34.0, 0.0));
        app.insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        let node = app
            .world_mut()
            .spawn((crate::layout::SafeAreaNode::new(), Node::default()))
            .id();
        for _frame in 0..3 {
            app.update();
            let data = resource(&app);
            assert_eq!(data.view_padding.bottom, 34.0, "basis survives");
            assert_eq!(data.view_insets.bottom, 300.0);
            assert_eq!(data.padding().bottom, 0.0, "derived padding collapses");
            let padding = app.world().get::<Node>(node).map(|n| n.padding);
            assert_eq!(
                padding.map(|p| p.bottom),
                Some(bevy::ui::Val::Px(0.0)),
                "the safe-area node derives the same padding"
            );
        }
        app.world_mut()
            .resource_mut::<ViewInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        app.update();
        assert_eq!(resource(&app).padding().bottom, 34.0);
        assert_eq!(
            app.world().get::<Node>(node).map(|n| n.padding.bottom),
            Some(bevy::ui::Val::Px(34.0))
        );
    }

    #[test]
    fn legacy_safe_area_is_the_basis_while_no_view_padding_is_driven() {
        // WP-1 fallback rule inside the mirror: only the legacy
        // `SafeAreaInsets` and the keyboard are driven, so the basis
        // is the legacy value and the keyboard shrinks just the
        // bottom.
        let mut app = media_app();
        app.insert_resource(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        app.insert_resource(ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        app.update();
        let data = resource(&app);
        assert_eq!(data.view_padding, SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        assert_eq!(data.padding(), SafeAreaInsets::new(47.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn driven_zero_view_padding_keeps_the_legacy_basis_characterization() {
        // Characterization (documented WP-1 sentinel, mirrored by
        // `sync_safe_area_system`): an all-zero `ViewPaddingInsets`
        // reads as "not driven", so the basis falls back to the
        // legacy `SafeAreaInsets`. A host that legitimately drives
        // zero padding must therefore also zero the legacy resource;
        // changing this rule needs the mirror in `sync_safe_area_system`
        // to change with it — pinned here so the pair cannot drift.
        let legacy = SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0);
        let zero_view_padding = ViewPaddingInsets::default();
        let (basis, transient) = basis_and_transient(Some(&legacy), Some(&zero_view_padding), None);
        assert_eq!(basis, Some(legacy));
        assert_eq!(transient, None);

        // A non-zero driven view padding wins over the legacy value.
        let driven = ViewPaddingInsets::new(10.0, 0.0, 20.0, 0.0);
        let (basis, _) = basis_and_transient(Some(&legacy), Some(&driven), None);
        assert_eq!(basis, Some(SafeAreaInsets::new(10.0, 0.0, 20.0, 0.0)));
    }

    #[test]
    fn gesture_settings_mirror_the_gesture_config() {
        // F4: `gestureSettings` mirrors `GestureConfig.touch_slop_dp`
        // (18dp default, `gesture_types.rs`) — one slop source.
        let mut app = media_app();
        app.update();
        assert_eq!(resource(&app).gesture_settings.touch_slop_dp, 18.0);

        app.world_mut()
            .resource_mut::<GestureConfig>()
            .set_touch_slop_dp(24.0);
        app.update();
        assert_eq!(resource(&app).gesture_settings.touch_slop_dp, 24.0);

        // A corrupt config value sanitises to the Flutter default.
        app.world_mut()
            .resource_mut::<GestureConfig>()
            .touch_slop_dp = f32::NAN;
        app.update();
        assert_eq!(resource(&app).gesture_settings.touch_slop_dp, 18.0);
    }

    #[test]
    fn reduce_motion_syncs_with_motion_config_and_disable_animations_is_host_fed() {
        // ADAPT-01 separation: Flutter's `reduceMotion` is the
        // crossfade preference (`media_query.dart:763-767`) — that
        // is the flag the sync mirrors into `UiMotionConfig.
        // reduced_motion` through the previous-pair rule.
        // `disableAnimations` is the engine flag
        // (`media_query.dart:734-742`): host-fed, preserved, and it
        // never drives the motion config.
        let mut app = media_app();
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .reduce_motion = true;
        app.update();
        assert!(
            app.world().resource::<UiMotionConfig>().reduced_motion,
            "media query drives the motion config"
        );

        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .reduce_motion = false;
        app.update();
        assert!(
            !app.world().resource::<UiMotionConfig>().reduced_motion,
            "and back"
        );

        app.world_mut()
            .resource_mut::<UiMotionConfig>()
            .set_reduced_motion(true);
        app.update();
        assert!(
            resource(&app).reduce_motion,
            "the motion config drives the media query back"
        );

        // The engine flag survives untouched and drives nothing.
        app.world_mut()
            .resource_mut::<MediaQueryData>()
            .disable_animations = true;
        app.world_mut()
            .resource_mut::<UiMotionConfig>()
            .set_reduced_motion(false);
        app.update();
        let data = resource(&app);
        assert!(data.disable_animations, "host-fed engine flag is preserved");
        assert!(!data.reduce_motion, "only the config side moved");
        assert!(
            !app.world().resource::<UiMotionConfig>().reduced_motion,
            "disableAnimations never drives the motion config"
        );
    }

    #[test]
    fn plugin_registers_the_resource_and_syncs_windows() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, crate::UiFoundationPlugin));
        let window = app
            .world_mut()
            .spawn((test_window(800.0, 600.0, 2.0), PrimaryWindow))
            .id();
        app.update();
        app.update();
        let data = resource(&app);
        assert_eq!(data.size, bevy::math::Vec2::new(800.0, 600.0));
        assert_eq!(data.device_pixel_ratio, 2.0);
        assert!(
            app.world().get::<MediaQueryDataComponent>(window).is_some(),
            "the window entity carries its component"
        );
    }
}

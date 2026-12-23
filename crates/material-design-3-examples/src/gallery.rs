//! Interactive Material Design 3 + base-widget gallery.
//!
//! The example is built in three layers:
//!
//! 1. A **control bar** assembled from `bevy_ui_foundation` (`Row`, `Container`,
//!    `Column`) plus Material Design 3 buttons with live toggles for theme
//!    polarity, contrast, reduced motion, and the viewport-breakpoint preset.
//! 2. A **base primitives catalog** that demonstrates `Row`, `Column`, `Stack`
//!    with a `Positioned` badge, `Grid(3)`, `Divider`, `ClipRRect`, `Opacity`,
//!    `ScrollView`, a 1,000-entry `VirtualListView`, `AnimatedBox`,
//!    `AnimatedOpacity`, and a `ReactiveText` binding. Wave 7 adds cards for the
//!    Wave-6 primitives: layout boxes/table, display transforms/implicit motion,
//!    scroll paging/scrollbars, and input/overlay widgets.
//! 3. The **official MD3 categories**: Actions, Communication, Containment,
//!    Navigation, Selection, and Text Inputs.
//!
//! The breakpoint preset narrows the preview frame live, so the whole showcase
//! can be inspected at desktop, tablet, and phone widths. Reduced motion flows
//! from `Md3Theme::reduced_motion` into `UiMotionConfig::reduced_motion` (the
//! `Md3Plugin` keeps both in sync), so every spring and loading indicator stops.
//!
//! The same controls are available on the keyboard: `T` (polarity), `C`
//! (contrast), `S` (seed), `M` (reduced motion), `R` (RTL), and `B`
//! (breakpoint cycle).
//!
//! `--family base|material|cupertino` (case-insensitive) selects the
//! design-system family: `base` shows only the primitives catalog, `material`
//! (the default) the full page, and `cupertino` the catalog plus the Cupertino
//! showcase.
//!
//! Run it with:
//!
//! ```text
//! cargo run -p material-design-3-examples --example gallery
//! ```
//!
//! The `default-assets` feature is optional. Without it the gallery uses the
//! geometric icon fallbacks and Bevy's default font (for example:
//! `cargo run -p material-design-3-examples --example gallery --features default-assets`).
//!
//! Passing `--capture-dir <path>` switches to a non-interactive capture run:
//! the window is fixed at 1280 x 900 and the eight documented theme presets are
//! rendered and saved as PNG files into `<path>` before the app exits. Without
//! the flag the example behaves exactly like the interactive gallery.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::doc_markdown,
    clippy::if_not_else,
    clippy::items_after_statements,
    clippy::needless_collect,
    clippy::option_if_let_else,
    clippy::option_option,
    clippy::redundant_pub_crate,
    clippy::similar_names,
    clippy::str_to_string,
    clippy::suboptimal_flops,
    clippy::too_many_lines,
    clippy::trivially_copy_pass_by_ref,
    clippy::unwrap_used,
    clippy::used_underscore_binding,
    clippy::vec_init_then_push,
    clippy::wildcard_imports,
    reason = "this is the gallery showcase binary: the allow-listed lints fire on demo-only construction code (screenshot capture, section spawns, fixture setup), not on library API"
)]

use std::path::{Path, PathBuf};

use bevy::ecs::observer::On;
use bevy::image::Image;
use bevy::input::ButtonInput;
use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::text::{FontWeight, LetterSpacing, LineHeight};
use bevy::ui::{AlignSelf, ComputedNode, InlineDirection, ScrollPosition, ZIndex};

use bevy_ui_foundation::{
    Alignment, AnimatedBox, AnimatedBoxState, AnimatedCrossFade, AnimatedOpacity,
    AnimatedOpacityState, AnimatedRotation, AnimatedScale, AnimatedSlide, AppReactiveUiExt,
    BoxConstraints, ClipRRect, ClipRect, Column, ConstrainedBox, Container, CrossAxisAlignment,
    DismissDirection, Dismissible, DismissibleDismissed, Divider, EasingCurve, FadeInImage,
    FractionalTranslation, FractionallySizedBox, GestureActivated, GestureDetector,
    GestureDoubleTapped, GestureLongPressed, Grid, IndexedStack, IntoUiElement, LimitedBox,
    MouseCursor, MouseRegion, Offstage, Opacity, OverflowBar, OverlayPortal, OverlayPortalBuilder,
    ParentElement, PopScope, Positioned, ReactiveEffect, ReactiveSyncSet, ReactiveText, Row,
    ScrollView, ScrollViewState, SpringDescription, Stack, StackFit, Styled, Table,
    TableColumnWidth, TableRow, UiMotionConfig, UiText, UiTextOverflow, VirtualListState,
    VirtualListView, Visibility,
};

use bevy_ui_material::components::actions::{Md3ButtonGroupState, Md3ButtonIcon};
use bevy_ui_material::components::communication::{Md3ProgressState, Md3TooltipContent};
use bevy_ui_material::components::containment::Md3CarouselLayout;
use bevy_ui_material::components::navigation::Md3NavigationDestination;
use bevy_ui_material::components::selection::{Md3ChipState, Md3MenuItem};
use bevy_ui_material::components::text_inputs::Md3TextFieldVariant;
use bevy_ui_material::core::assets::Md3IconId;
use bevy_ui_material::core::events::Activate;
use bevy_ui_material::{
    ContrastLevel, ElevationLevel, LayoutDirection, Md3AppBar, Md3Badge, Md3ButtonGroup,
    Md3ButtonSize, Md3ButtonVariant, Md3Card, Md3Carousel, Md3Checkbox, Md3Chip, Md3ChipKind,
    Md3ColorScheme, Md3CommonButton, Md3Divider, Md3ExtendedFab, Md3Fab, Md3IconButton,
    Md3IconFontOverride, Md3ListItem, Md3LoadingIndicator, Md3Menu, Md3NavigationBar, Md3Plugin,
    Md3ProgressIndicator, Md3RadioButton, Md3Search, Md3Slider, Md3SplitButton, Md3Switch, Md3Tabs,
    Md3TextField, Md3TextFontOverride, Md3Theme, Md3Toolbar, Md3Tooltip, MenuPopup, SchemeVariant,
    SemanticToken, ThemeBackgroundColor, ThemeBorderColor, ThemeMode, ThemeTextColor,
    ThemeTypography, TypeScaleToken, nearest_typography,
};

/// Seed colours cycled by the "Seed" control.
pub const SEEDS: [Color; 5] = [
    Color::srgb_u8(0x38, 0x8E, 0x3C),
    Color::srgb_u8(0x67, 0x50, 0xA4),
    Color::srgb_u8(0x00, 0x60, 0xAC),
    Color::srgb_u8(0x8B, 0x50, 0x00),
    Color::srgb_u8(0xBA, 0x1A, 0x1A),
];

/// Half period of the `AnimatedBox` / `AnimatedOpacity` demo pulse, in seconds.
const PULSE_HALF_SECS: f32 = 0.9;

/// Duration of the motion demo's timed transitions, in seconds.
///
/// Mirrors the Flutter gallery's `AnimatedContainer` / `AnimatedOpacity`
/// `Duration(milliseconds: 650)`.
const MOTION_TRANSITION_SECS: f32 = 0.65;

/// Period of one turn of the indeterminate wavy circular ring, in seconds.
///
/// Mirrors the Flutter gallery's `_WavyCircularProgress` controller
/// (`Duration(milliseconds: 1400)` per turn).
const WAVY_CIRCULAR_TURN_SECS: f32 = 1.4;

/// Number of logical rows in the virtualized demo list.
const VIRTUAL_ITEM_COUNT: usize = 1_000;

/// Marker for the live theme summary line.
#[derive(Component)]
pub(crate) struct StatusLabel;

/// Marker for all root layout nodes whose writing direction follows the theme.
#[derive(Component)]
pub struct GalleryRoot;

/// Semantic widget key shared with the Flutter gallery's `ValueKey`s.
///
/// The interaction parity driver resolves `{"key": "..."}` scenario targets
/// through this marker, so a Bevy showcase widget answers to the same key as
/// its Flutter counterpart (for example `cupertino.switch`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParityKey(
    /// Semantic key resolved by the parity interaction driver.
    pub &'static str,
);

/// Marker for the control bar and primitives catalog.
///
/// Their ad-hoc text mirrors Flutter's ambient `DefaultTextStyle`
/// (`textTheme.bodyMedium`, 14 sp on a 20 sp line), so the gallery-only
/// typography system applies the same 20/14 line-height ratio there without
/// touching the design-token text of the MD3 component sections.
#[derive(Component)]
pub(crate) struct GalleryTopBand;

/// Marker for the preview frame whose width follows the breakpoint preset.
#[derive(Component)]
pub struct PreviewFrame;

/// Marker for the outer page scroll view that hosts the preview frame.
#[derive(Component)]
pub struct PageScroller;

/// Marker for the wrapping row that lays out the primitive catalog cards.
///
/// Its measured width drives the column-width sync in
/// [`sync_preview_width`], mirroring the Flutter catalog's `LayoutBuilder`.
#[derive(Component)]
pub(crate) struct PrimitiveCardsRow;

/// Marker for a primitive catalog card ([`spawn_primitive_card`]).
///
/// Only these cards get the synced fixed column width; the MD3 section grid
/// keeps its own flexible sizing.
#[derive(Component)]
pub(crate) struct PrimitiveCard;

/// Marker for the 1,000-entry demo virtual list.
#[derive(Component)]
pub(crate) struct DemoVirtualList;

/// Marker for the timed demo box.
#[derive(Component)]
pub(crate) struct DemoAnimatedBox;

/// Marker for the timed demo opacity layer.
#[derive(Component)]
pub(crate) struct DemoAnimatedOpacity;

/// Status label beside the animated box (`expand` / `collapse`).
#[derive(Component)]
pub(crate) struct DemoMotionLabel;

/// Marker for the Expressive loading orb rotated by the animation system.
#[derive(Component)]
pub(crate) struct LoadingOrb;

/// Viewport presets that limit the preview frame width live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Breakpoint {
    /// 1280 logical pixels, matching a desktop window.
    #[default]
    Desktop,
    /// 720 logical pixels, matching a tablet.
    Tablet,
    /// 420 logical pixels, matching a phone.
    Mobile,
}

impl Breakpoint {
    /// Every preset in stable declaration order.
    const ALL: [Self; 3] = [Self::Desktop, Self::Tablet, Self::Mobile];

    /// Preview width of this preset in logical pixels.
    #[must_use]
    const fn width_px(self) -> f32 {
        match self {
            Self::Desktop => 1280.0,
            Self::Tablet => 720.0,
            Self::Mobile => 420.0,
        }
    }

    /// Short label shown on the control button and in the status line.
    #[must_use]
    const fn label(self) -> &'static str {
        match self {
            Self::Desktop => "Desktop 1280",
            Self::Tablet => "Tablet 720",
            Self::Mobile => "Mobile 420",
        }
    }

    /// Next preset in [`Self::ALL`] order, wrapping back to the first.
    #[must_use]
    const fn next(self) -> Self {
        match self {
            Self::Desktop => Self::Tablet,
            Self::Tablet => Self::Mobile,
            Self::Mobile => Self::Desktop,
        }
    }
}

/// Live breakpoint state of the preview frame.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct GalleryLayout {
    /// Currently selected viewport preset.
    breakpoint: Breakpoint,
    /// Optional exact preview width in logical pixels, overriding
    /// `breakpoint` while set. The parity interaction driver pins the
    /// Cupertino showcases to 620 px (the Flutter driver's
    /// `breakpoint_px`), which no preset matches; the interactive gallery
    /// never sets this, so its behaviour is unchanged.
    pub width_override_px: Option<f32>,
}

impl GalleryLayout {
    /// Preview width currently in effect (override, else breakpoint preset).
    fn preview_width_px(&self) -> f32 {
        self.width_override_px
            .unwrap_or_else(|| self.breakpoint.width_px())
    }
}

/// Design-system family rendered by the preview.
///
/// `Base` shows only the primitive catalog, `Material` keeps the full MD3
/// page, and `Cupertino` swaps the MD3 categories for the Cupertino showcase.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GalleryFamily {
    /// Base primitives catalog only.
    Base,
    /// Base catalog plus the six MD3 categories.
    #[default]
    Material,
    /// Base catalog plus the Cupertino showcase.
    Cupertino,
}

impl GalleryFamily {
    /// Every family in control-bar order.
    const ALL: [Self; 3] = [Self::Base, Self::Material, Self::Cupertino];

    /// Short label shown on the control button.
    #[must_use]
    const fn label(self) -> &'static str {
        match self {
            Self::Base => "Base",
            Self::Material => "Material 3",
            Self::Cupertino => "Cupertino",
        }
    }

    /// Lower-case value accepted by `--family`.
    #[must_use]
    const fn cli_name(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Material => "material",
            Self::Cupertino => "cupertino",
        }
    }

    /// Parses a case-insensitive `--family` value.
    #[must_use]
    pub fn from_cli(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|family| value.eq_ignore_ascii_case(family.cli_name()))
    }
}

#[path = "gallery/actions.rs"]
mod actions;
#[path = "gallery/animation.rs"]
mod animation;
#[path = "gallery/capture.rs"]
mod capture;
#[path = "gallery/catalog.rs"]
mod catalog;
#[path = "gallery/catalog_cards.rs"]
mod catalog_cards;
#[path = "gallery/communication.rs"]
mod communication;
#[path = "gallery/communication_extra.rs"]
mod communication_extra;
#[path = "gallery/containment.rs"]
mod containment;
#[path = "gallery/containment_extra.rs"]
mod containment_extra;
#[path = "gallery/content.rs"]
mod content;
#[path = "gallery/controls.rs"]
mod controls;
#[path = "gallery/cupertino.rs"]
mod cupertino;
#[path = "gallery/cupertino_extra.rs"]
mod cupertino_extra;
#[path = "gallery/navigation.rs"]
mod navigation;
#[path = "gallery/selection.rs"]
mod selection;
#[path = "gallery/shared.rs"]
mod shared;
#[path = "gallery/text_input.rs"]
mod text_input;

use actions::spawn_actions_section;
pub(crate) use animation::{
    animate_loading_orbs, animate_motion_demo, refresh_demo_palette, track_virtual_list_stats,
};
pub use capture::set_section_filter_override;
use capture::{
    CaptureSession, capture_dir_from_args, family_from_args, gallery_window,
    log_interactive_window_geometry, run_capture_session, section_filter,
};
use catalog::spawn_primitives_catalog;
use communication::spawn_communication_section;
pub(crate) use communication_extra::animate_snackbar_preview_loop;
use containment::spawn_containment_section;
pub use content::rebuild_preview_on_scheme_change;
pub use content::spawn_family_gallery_content;
use content::{spawn_column, spawn_page_scroller, spawn_preview_frame, spawn_row, spawn_section};
pub use controls::sync_page_scroll_extents;
use controls::{PRIMITIVE_CARD_MIN_WIDTH_PX, spawn_header};
pub(crate) use controls::{
    apply_keyboard_shortcuts, sync_layout_direction, sync_option_labels, sync_preview_width,
    sync_status_label,
};
use cupertino::spawn_cupertino_sections;
pub(crate) use cupertino::sync_cupertino_theme;
use navigation::spawn_navigation_section;
use selection::spawn_selection_section;
use text_input::spawn_text_input_section;

/// The option groups exposed by the control bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlGroup {
    /// Light / dark appearance.
    Polarity,
    /// Standard / medium / high contrast.
    Contrast,
    /// Reduced motion on / off.
    Motion,
    /// Desktop / tablet / mobile preview width.
    Breakpoint,
    /// Base / Material 3 / Cupertino design-system family.
    Family,
}

/// One selectable button inside a control group.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct OptionButton {
    /// Group this option belongs to.
    group: ControlGroup,
    /// Zero-based index inside the group.
    index: usize,
    /// Visible base label without the active marker.
    label: &'static str,
}

impl OptionButton {
    /// Returns whether this option currently represents the live state.
    #[must_use]
    fn is_active(self, theme: &Md3Theme, layout: &GalleryLayout, family: GalleryFamily) -> bool {
        match self.group {
            ControlGroup::Polarity => theme.resolved().is_dark() == (self.index == 1),
            ControlGroup::Contrast => {
                let expected = match self.index {
                    1 => ContrastLevel::Medium,
                    2 => ContrastLevel::High,
                    _ => ContrastLevel::Standard,
                };
                theme.contrast == expected
            }
            ControlGroup::Motion => theme.reduced_motion == (self.index == 0),
            ControlGroup::Breakpoint => Breakpoint::ALL
                .get(self.index)
                .is_some_and(|preset| *preset == layout.breakpoint),
            ControlGroup::Family => GalleryFamily::ALL
                .get(self.index)
                .is_some_and(|candidate| *candidate == family),
        }
    }

    /// Applies this option to the live theme, layout, and family state.
    fn apply(self, theme: &mut Md3Theme, layout: &mut GalleryLayout, family: &mut GalleryFamily) {
        match self.group {
            ControlGroup::Polarity => {
                theme.mode = if self.index == 1 {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
            }
            ControlGroup::Contrast => {
                theme.contrast = match self.index {
                    1 => ContrastLevel::Medium,
                    2 => ContrastLevel::High,
                    _ => ContrastLevel::Standard,
                };
            }
            ControlGroup::Motion => theme.reduced_motion = self.index == 0,
            ControlGroup::Breakpoint => {
                if let Some(preset) = Breakpoint::ALL.get(self.index) {
                    layout.breakpoint = *preset;
                }
            }
            ControlGroup::Family => {
                if let Some(selected) = GalleryFamily::ALL.get(self.index) {
                    *family = *selected;
                }
            }
        }
    }

    /// Renders the label with a leading active/inactive marker.
    #[must_use]
    fn display_label(self, active: bool) -> String {
        let marker = if active { "\u{25CF} " } else { "\u{25CB} " };
        let label = self.label;
        format!("{marker}{label}")
    }
}

/// Number of currently materialized rows in the demo virtual list.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VirtualDemoStats {
    /// Rows that the virtualization window keeps alive right now.
    materialized: usize,
}

/// Live counters rendered by the `ReactiveText` motion demo.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MotionDemo {
    /// Completed expansion pulses since startup.
    pulses: u32,
    /// Whole seconds of runtime.
    elapsed_secs: u32,
}

/// Palette slice used by the animated demo primitives.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub(crate) struct DemoPalette {
    /// Collapsed-state fill.
    primary: Color,
    /// Expanded-state fill.
    tertiary: Color,
}

/// Which gesture the interactive input demo saw last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum GestureKind {
    /// A single tap.
    #[default]
    Tap,
    /// A double tap.
    DoubleTap,
    /// A long press.
    LongPress,
    /// A swipe-dismiss.
    Dismiss,
}

impl GestureKind {
    /// Flutter-side label rendered next to the gesture counter.
    const fn label(self) -> &'static str {
        match self {
            Self::Tap => "Tap",
            Self::DoubleTap => "DoubleTap",
            Self::LongPress => "LongPress",
            Self::Dismiss => "Dismiss",
        }
    }
}

/// Live counters shared by the gesture, dismissible, and reactive-effect demos.
///
/// The resource only changes on real pointer input, so reduced-motion captures
/// always render the initial `Tap · 0` state.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GestureDemo {
    /// Number of recorded gesture events.
    events: u32,
    /// Most recent gesture kind.
    last: GestureKind,
}

/// Images used by the `FadeInImage` demo.
#[derive(Resource, Debug, Clone)]
pub struct DemoImages {
    /// Fade-in target (also used as its own placeholder, like the Flutter demo).
    dot: Handle<Image>,
}

/// Identifies the inputs of a generated colour scheme and the selected
/// design-system family.
///
/// The preview subtree is rebuilt only when this key changes, so toggling
/// reduced motion does not discard scroll positions or animations.
///
/// Staleness checklist: `Md3Theme::color_scheme()` is generated from exactly
/// `seed_color`, `contrast`, `variant`, and the resolved dark flag (the four
/// theme fields mirrored here, plus `family`).
///
/// If a future theme field starts affecting the generated scheme, it must be
/// added here or the preview will keep stale colours; the
/// `scheme_key_tracks_color_relevant_theme_fields` test pins the current field
/// set in both directions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SchemeKey {
    /// Seed colour of the dynamic scheme.
    seed: Color,
    /// Contrast level of the scheme.
    contrast: ContrastLevel,
    /// Resolved dark-mode flag.
    dark: bool,
    /// Scheme variant spreading the seed across the palettes.
    variant: SchemeVariant,
    /// Design-system family shown by the preview.
    family: GalleryFamily,
}

impl SchemeKey {
    /// Captures the scheme- and family-relevant fields of `theme`.
    #[must_use]
    const fn from_theme(theme: &Md3Theme, family: GalleryFamily) -> Self {
        Self {
            seed: theme.seed_color,
            contrast: theme.contrast,
            dark: theme.is_dark(),
            variant: theme.variant,
            family,
        }
    }
}

/// Workspace root derived from this crate's manifest dir
/// (`crates/material-design-3-examples` → repo root).
///
/// Shared by the gallery binary and the parity interaction driver (which
/// depends on this crate) so the assets path is computed in exactly one
/// place.
#[must_use]
pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
}

/// Directory holding the gallery's fonts/sprites (`<workspace>/assets`).
#[must_use]
pub fn assets_dir() -> PathBuf {
    workspace_root().join("assets")
}

/// Material scrollbar geometry adopted explicitly at the gallery's themed
/// `ScrollView` sites (found-scroll-sliver WP-9/S-19 follow-up;
/// `material/scrollbar.dart:12-15`).
///
/// - `8 dp` resting thickness.
/// - `12 dp` hover-with-track thickness.
/// - `48 dp` minimum thumb length.
/// - Stadium corners (radius = thickness / 2).
///
/// The foundation `ScrollView` default is the Flutter `RawScrollbar` primitive
/// (`6 dp` / `18 dp` / square), so Material-looking bars pass these values
/// explicitly.
const MD3_SCROLLBAR_THICKNESS_DP: f32 = 8.0;
const MD3_SCROLLBAR_HOVER_THICKNESS_DP: f32 = 12.0;
const MD3_SCROLLBAR_MIN_THUMB_DP: f32 = 48.0;
const MD3_SCROLLBAR_CORNER_RADIUS_DP: f32 = MD3_SCROLLBAR_THICKNESS_DP / 2.0;

/// Resting thumb colour, derived from `on_surface`.
///
/// Material scrollbar colours use `on_surface` with per-state alphas
/// (`material_ui/scrollbar.dart` thumb/track/hover/drag): light
/// 0.1/0.03/0.5/0.6, dark 0.3/0.05/0.65/0.75.
fn md3_scrollbar_thumb_color(scheme: &Md3ColorScheme) -> Color {
    scheme
        .on_surface
        .with_alpha(if scheme.is_dark { 0.3 } else { 0.1 })
}

/// Track colour behind the thumb: `on_surface` at alpha 0.03 (light) or 0.05
/// (dark).
fn md3_scrollbar_track_color(scheme: &Md3ColorScheme) -> Color {
    scheme
        .on_surface
        .with_alpha(if scheme.is_dark { 0.05 } else { 0.03 })
}

/// Thumb colour while the pointer hovers the bar: alpha 0.5 (light) or 0.65
/// (dark).
fn md3_scrollbar_hover_color(scheme: &Md3ColorScheme) -> Color {
    scheme
        .on_surface
        .with_alpha(if scheme.is_dark { 0.65 } else { 0.5 })
}

/// Thumb colour while dragging: alpha 0.6 (light) or 0.75 (dark).
fn md3_scrollbar_drag_color(scheme: &Md3ColorScheme) -> Color {
    scheme
        .on_surface
        .with_alpha(if scheme.is_dark { 0.75 } else { 0.6 })
}

/// Registers the gallery's startup and update systems (14 update systems).
///
/// Single registration point shared by the interactive gallery (`run`) and
/// the parity interaction driver (which depends on this crate), so
/// a system added here runs under replay automatically instead of drifting
/// between two duplicated lists. Order is preserved from the original
/// gallery registration.
pub fn register_gallery_systems(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                apply_gallery_text_metrics,
                apply_keyboard_shortcuts,
                sync_status_label,
                sync_option_labels,
                sync_layout_direction,
                sync_preview_width,
                sync_page_scroll_extents,
                sync_cupertino_theme,
                rebuild_preview_on_scheme_change,
                refresh_demo_palette,
                animate_motion_demo,
                track_virtual_list_stats,
                animate_loading_orbs,
                animate_snackbar_preview_loop,
            ),
        )
        // The preview rebuild despawns and respawns the whole preview
        // subtree. Running the reactive sync set only after it (with the
        // sync point the ordering inserts) guarantees effect closures
        // never queue commands against entities the rebuild replaced in
        // the same frame.
        .configure_sets(
            Update,
            ReactiveSyncSet.after(rebuild_preview_on_scheme_change),
        );
}

/// Builds and runs the interactive (or capture-mode) gallery app.
///
/// Entry point of the thin `gallery` example binary.
pub fn run() -> AppExit {
    let capture_dir = capture_dir_from_args();
    let window = gallery_window(capture_dir.is_some());

    let mut app = App::new();
    register_gallery_systems(
        app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(window),
                ..default()
            })
            .set(AssetPlugin {
                file_path: assets_dir().display().to_string(),
                ..default()
            }),
    )
    .add_plugins(Md3Plugin)
    // The Cupertino showcase is part of the same binary; the plugin is
    // idempotent and only registers its own resources/systems.
    .add_plugins(bevy_ui_cupertino::CupertinoPlugin)
    // Start on `SEEDS[0]` (document green) so the Bevy gallery and the Flutter
    // golden screenshots share the exact same first seed.
    .insert_resource({
        let mut theme = Md3Theme::default();
        theme.set_seed_color(SEEDS[0]);
        theme
    })
    .insert_resource(family_from_args())
    .init_resource::<GalleryLayout>()
    .init_resource::<VirtualDemoStats>()
    .init_resource::<MotionDemo>()
    .init_resource::<GestureDemo>()
    // `ReactiveText` bindings are change-gated on the bound resource.
    .register_reactive_resource::<VirtualDemoStats>()
    .register_reactive_resource::<MotionDemo>()
    .register_reactive_resource::<GestureDemo>(),
    );

    if let Some(output_dir) = capture_dir {
        if let Err(error) = std::fs::create_dir_all(&output_dir) {
            warn!(
                "Failed to create capture directory {}: {error}",
                output_dir.display()
            );
        }
        info!("Capturing gallery presets into {}", output_dir.display());
        app.insert_resource(CaptureSession::new(output_dir))
            .add_systems(
                Update,
                run_capture_session
                    .after(rebuild_preview_on_scheme_change)
                    // The scroll offset is applied after the extents are
                    // re-measured, so the final write wins before the shot.
                    .after(sync_page_scroll_extents),
            );
    } else {
        app.add_systems(Update, log_interactive_window_geometry);
    }

    app.run()
}

// ---------------------------------------------------------------------------
// Fonts and text metrics
// ---------------------------------------------------------------------------

/// Explicit Flutter `fontWeight` for gallery text whose shared `UiText` helper
/// cannot express a weight (section titles, the header title, catalog
/// headings). All other gallery text uses Flutter's regular weight.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct GalleryTextWeight(u16);

/// Applies the gallery-only text metrics to ad-hoc gallery text.
///
/// Sets explicit `GalleryTextWeight`s, fills unset letter spacing with
/// Flutter's ambient `bodyMedium` tracking, and gives top-band text the
/// matching 20/14 line-height ratio. Token-bound text, widgets that pin their
/// own spacing, and Cupertino modal subtrees are skipped when filling these
/// ambient values.
pub(crate) fn apply_gallery_text_metrics(
    theme: Res<Md3Theme>,
    mut commands: Commands,
    typographies: Query<&ThemeTypography>,
    parents: Query<&ChildOf>,
    menus: Query<(), With<MenuPopup>>,
    chips: Query<(), With<Md3ChipState>>,
    cupertino_scopes: Query<(), With<bevy_ui_cupertino::CupertinoInterfaceLevelScope>>,
    top_bands: Query<(), With<GalleryTopBand>>,
    mut texts: Query<
        (
            Entity,
            &mut TextFont,
            &mut LetterSpacing,
            Option<&GalleryTextWeight>,
            Option<&mut LineHeight>,
        ),
        Without<Md3ButtonIcon>,
    >,
) {
    // Flutter's `Material` installs `textTheme.bodyMedium` as the ambient
    // `DefaultTextStyle`, so every ad-hoc `Text` that leaves `letterSpacing`
    // unset inherits bodyMedium's 0.25 tracking — independently of the size it
    // overrides. Token-bound text gets its own tracking from
    // `sync_theme_typography_system`. Explicitly set tracking is respected:
    // the ambient value only fills the unset (default-zero) slot, and
    // Cupertino modal subtrees — roots carrying
    // `CupertinoInterfaceLevelScope` (dialogs, action sheets, sheets, popup
    // surfaces) — resolve their own `CupertinoTheme` styles in Flutter, so
    // the Material ambient tracking must not leak into them.
    // Flutter scales only `fontSize` through the text scaler
    // (`text_style.dart:1424`); tracking passes through unscaled.
    let ambient = TypeScaleToken::BodyMedium
        .style()
        .letter_spacing(theme.effective_text_scale());
    // The same ambient style keeps bodyMedium's `20 / 14` line-height ratio
    // when a widget overrides only `fontSize`. Bevy's default is `1.2`, which
    // made every gallery block a few pixels shorter than Flutter and pulled
    // the whole catalog upward.
    const AMBIENT_LINE_HEIGHT_RATIO: f32 = 20.0 / 14.0;

    for (entity, mut font, mut spacing, weight, line_height) in &mut texts {
        if let Some(weight) = weight {
            let weight = FontWeight(weight.0);
            if font.weight != weight {
                font.weight = weight;
            }
        }

        let token_bound = nearest_typography(entity, &typographies, &parents).is_some();
        if !token_bound
            && !has_pinned_spacing_ancestor(entity, &parents, &menus, &chips, &cupertino_scopes)
            && *spacing == LetterSpacing::default()
            && *spacing != ambient
        {
            *spacing = ambient;
        }

        // Only the top band needs the ambient line height; the component
        // sections keep their own (already tuned) text metrics.
        if token_bound || !has_top_band_ancestor(entity, &parents, &top_bands) {
            continue;
        }
        // `RelativeToFont` has the same semantics as Flutter's
        // `TextStyle.height` multiplier.
        let expected = LineHeight::RelativeToFont(AMBIENT_LINE_HEIGHT_RATIO);
        if let Some(mut current) = line_height {
            if *current != expected {
                *current = expected;
            }
        } else {
            commands.entity(entity).insert(expected);
        }
    }
}

/// Returns `true` when `entity` is a descendant of a [`GalleryTopBand`] root.
fn has_top_band_ancestor(
    entity: Entity,
    parents: &Query<&ChildOf>,
    top_bands: &Query<(), With<GalleryTopBand>>,
) -> bool {
    let mut current = entity;
    for _ in 0..16 {
        if top_bands.contains(current) {
            return true;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
    false
}

/// Returns `true` when `entity` or one of its ancestors belongs to a widget
/// whose Flutter style pins the letter spacing itself: menus and chips pin
/// it to zero, and Cupertino modal subtrees (roots carrying
/// `CupertinoInterfaceLevelScope`) resolve it from their own
/// `CupertinoTheme` styles instead of the Material ambient style.
fn has_pinned_spacing_ancestor(
    entity: Entity,
    parents: &Query<&ChildOf>,
    menus: &Query<(), With<MenuPopup>>,
    chips: &Query<(), With<Md3ChipState>>,
    cupertino_scopes: &Query<(), With<bevy_ui_cupertino::CupertinoInterfaceLevelScope>>,
) -> bool {
    let mut current = entity;
    for _ in 0..8 {
        if menus.contains(current) || chips.contains(current) || cupertino_scopes.contains(current)
        {
            return true;
        }
        let Ok(parent) = parents.get(current) else {
            return false;
        };
        current = parent.parent();
    }
    false
}

/// Startup system that loads the gallery fonts/images and spawns the root
/// layout, header, and preview frame.
pub fn setup(
    mut commands: Commands,
    theme: Res<Md3Theme>,
    layout: ResMut<GalleryLayout>,
    asset_server: Res<AssetServer>,
) {
    // `run` inserts the CLI-selected family; the parity driver re-runs
    // `setup` on reset without inserting one, so it needs the default here.
    commands.init_resource::<GalleryFamily>();
    let inter: Handle<Font> = asset_server.load("fonts/Inter-Variable.ttf");
    commands.insert_resource(Md3TextFontOverride::new(inter));
    let icons: Handle<Font> = asset_server.load("fonts/MaterialSymbolsRounded.ttf");
    commands.insert_resource(Md3IconFontOverride::new(icons));
    let cupertino_icons: Handle<Font> = asset_server.load("fonts/CupertinoIcons.ttf");
    commands.insert_resource(bevy_ui_cupertino::CupertinoIconFontOverride(
        cupertino_icons,
    ));
    commands.insert_resource(DemoImages {
        dot: asset_server.load("sprites/dot.png"),
    });
    #[cfg(feature = "default-assets")]
    {
        commands.insert_resource(bevy_ui_material::Md3FontRegistry::with_default_assets(
            &asset_server,
        ));
        commands.insert_resource(bevy_ui_material::Md3IconRegistry::with_default_assets());
    }

    let scheme = theme.color_scheme();
    commands.insert_resource(DemoPalette {
        primary: scheme.primary,
        tertiary: scheme.tertiary,
    });

    commands.spawn(Camera2d);

    let root = commands
        .spawn((
            GalleryRoot,
            ParityKey("md3-gallery-root"),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(16.0)),
                row_gap: Val::Px(6.0),
                ..default()
            },
            BackgroundColor(scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
        ))
        .id();

    spawn_header(&mut commands, root, &theme);
    let scroller = spawn_page_scroller(&mut commands, root, &scheme);
    let _preview = spawn_preview_frame(&mut commands, scroller, &layout);
}

#[cfg(test)]
mod tests {
    use super::capture::{INTERACTIVE_WINDOW_HEIGHT, INTERACTIVE_WINDOW_WIDTH};

    /// Pins the interactive window geometry: the interactive branch pins
    /// `scale_factor_override` to 1.0 (the GTK integer scale, like the
    /// capture branch), so the effective scale factor stays 1.0 whatever
    /// fractional scale the Wayland backend reports, and the logical
    /// window remains the Flutter GTK default (1280x720) at every display
    /// scale. The creation-time physical size is the requested 1280x720,
    /// and with the override bevy_winit requests that physical size from
    /// winit, whose logical conversion at the preferred scale (sent before
    /// the first configure) reports the same physical size back — so
    /// `physical / scale_factor` never drifts to a smaller logical window.
    #[test]
    fn interactive_window_resolution_keeps_logical_size_at_any_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let mut resolution = bevy::window::WindowResolution::new(
                INTERACTIVE_WINDOW_WIDTH,
                INTERACTIVE_WINDOW_HEIGHT,
            )
            .with_scale_factor_override(1.0);
            assert_eq!(resolution.scale_factor_override(), Some(1.0));
            assert_eq!(resolution.physical_width(), 1280);
            assert_eq!(resolution.physical_height(), 720);
            // A backend scale change lands in the base scale factor only;
            // the override keeps the effective factor at 1.0, so the
            // logical size is unchanged.
            resolution.set_scale_factor(scale);
            assert_eq!(resolution.base_scale_factor(), scale);
            assert_eq!(resolution.scale_factor(), 1.0);
            assert_eq!(resolution.width(), 1280.0);
            assert_eq!(resolution.height(), 720.0);

            // Contrast: without the override, a backend scale change
            // alone (physical size unchanged, as in
            // `react_to_scale_factor_change`) shrinks the logical window.
            let mut unpinned = bevy::window::WindowResolution::new(
                INTERACTIVE_WINDOW_WIDTH,
                INTERACTIVE_WINDOW_HEIGHT,
            );
            unpinned.set_scale_factor(scale);
            assert_eq!(unpinned.width(), 1280.0 / scale);
            assert_eq!(unpinned.height(), 720.0 / scale);
        }
    }

    /// Pins the `SchemeKey` staleness checklist: every field that feeds
    /// `Md3Theme::color_scheme()` (seed, contrast, variant, resolved dark)
    /// plus the family must change the key, and the non-colour fields
    /// (reduced motion, text scale, direction, locale) must not — otherwise
    /// the preview rebuilds either too eagerly (losing scroll state) or,
    /// worse, too lazily (stale colours).
    #[test]
    fn scheme_key_tracks_color_relevant_theme_fields() {
        use super::{GalleryFamily, SchemeKey};
        use bevy::prelude::Color;
        use bevy_ui_material::{ContrastLevel, Md3Theme, SchemeVariant, ThemeMode};

        let mut base_theme = Md3Theme::default();
        base_theme.set_mode(ThemeMode::Light);
        let base = SchemeKey::from_theme(&base_theme, GalleryFamily::Material);
        assert_eq!(base.seed, base_theme.seed_color);
        assert_eq!(base.contrast, base_theme.contrast);
        assert_eq!(base.dark, base_theme.is_dark());
        assert_eq!(base.variant, base_theme.variant);
        assert_eq!(base.family, GalleryFamily::Material);

        let mut changed_seed = base_theme.clone();
        changed_seed.set_seed_color(Color::srgb(0.1, 0.2, 0.3));
        assert_ne!(
            SchemeKey::from_theme(&changed_seed, GalleryFamily::Material),
            base
        );

        let mut changed_contrast = base_theme.clone();
        changed_contrast.set_contrast(ContrastLevel::High);
        assert_ne!(
            SchemeKey::from_theme(&changed_contrast, GalleryFamily::Material),
            base
        );

        let mut changed_variant = base_theme.clone();
        changed_variant.set_variant(SchemeVariant::Vibrant);
        assert_ne!(
            SchemeKey::from_theme(&changed_variant, GalleryFamily::Material),
            base
        );

        let mut changed_dark = base_theme.clone();
        changed_dark.set_mode(ThemeMode::Dark);
        assert_ne!(
            SchemeKey::from_theme(&changed_dark, GalleryFamily::Material),
            base
        );

        assert_ne!(
            SchemeKey::from_theme(&base_theme, GalleryFamily::Cupertino),
            base
        );

        // Non-colour fields deliberately stay out of the key.
        let mut motion_only = base_theme;
        motion_only.set_reduced_motion(true);
        motion_only.set_text_scale(2.0);
        assert_eq!(
            SchemeKey::from_theme(&motion_only, GalleryFamily::Material),
            base
        );
    }

    /// Pins the ambient-tracking contract of `apply_gallery_text_metrics`:
    /// Flutter's Material `bodyMedium` tracking (0.25) is the default for
    /// ad-hoc text that leaves `letterSpacing` unset, but an explicitly set
    /// tracking (a Cupertino label's -0.41) and any text under a Cupertino
    /// modal scope root (dialog/popup/sheet subtrees resolving their own
    /// `CupertinoTheme` styles) must survive the system untouched.
    #[test]
    fn ambient_tracking_only_fills_unset_spacing_and_skips_cupertino_scopes() {
        use bevy::prelude::{App, ChildOf, MinimalPlugins, Text, TextFont, Update};
        use bevy::text::LetterSpacing;
        use bevy_ui_material::{Md3Theme, TypeScaleToken};

        let ambient = TypeScaleToken::BodyMedium
            .style()
            .letter_spacing(Md3Theme::default().effective_text_scale());
        assert_eq!(ambient, LetterSpacing::Px(0.25));

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.insert_resource(Md3Theme::default());
        app.add_systems(Update, super::apply_gallery_text_metrics);

        let world = app.world_mut();
        let plain_root = world.spawn_empty().id();
        let scope_root = world
            .spawn(bevy_ui_cupertino::CupertinoInterfaceLevelScope::elevated())
            .id();
        let spawn_text = |world: &mut bevy::ecs::world::World, parent, spacing| {
            world
                .spawn((
                    Text::new("Popup surface"),
                    TextFont::default(),
                    spacing,
                    ChildOf(parent),
                ))
                .id()
        };
        let unset = spawn_text(world, plain_root, LetterSpacing::Px(0.0));
        let explicit = spawn_text(world, plain_root, LetterSpacing::Px(-0.41));
        let scoped = spawn_text(world, scope_root, LetterSpacing::Px(0.0));

        app.update();

        let world = app.world();
        assert_eq!(world.get::<LetterSpacing>(unset), Some(&ambient));
        assert_eq!(
            world.get::<LetterSpacing>(explicit),
            Some(&LetterSpacing::Px(-0.41))
        );
        assert_eq!(
            world.get::<LetterSpacing>(scoped),
            Some(&LetterSpacing::Px(0.0))
        );
    }
}

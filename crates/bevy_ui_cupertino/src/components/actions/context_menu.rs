//! `CupertinoContextMenu`: the action sheet, its preview
//! surface, actions, and staged open and close transition state.

use std::fmt;
use std::sync::Arc;

use super::{
    AlignItems, BackgroundColor, BorderRadius, CUPERTINO_BUTTON_MIN_SIZE_DP, ChildOf, Color,
    Commands, Component, ContextMenuPortalOwner, CupertinoBgColor, CupertinoColors,
    CupertinoDynamicColor, CupertinoIcon, CupertinoTextColor, CupertinoThemeData, Entity,
    FlexDirection, FontSize, FontWeight, GestureDetector, InteractionDisabled, IntoUiElement,
    JustifyContent, Node, Overflow, OverlayPortalBuilder, Pickable, PositionType, Styled, TabIndex,
    Text, TextColor, TextFont, UiTransform, Val, Vec2, ZIndex, button_semantics,
    on_context_menu_activated, on_context_menu_drag, on_context_menu_drag_end,
    on_context_menu_drag_start, on_context_menu_long_press, on_context_menu_pointer_move,
    on_context_menu_secondary_click, on_context_menu_tap_cancelled, on_context_menu_tap_down,
    on_context_menu_tap_up, spawn_context_menu_action,
};
use crate::components::content::CupertinoWidgetContent;
use crate::foundations::localization::CupertinoLocalizationLabel;
use bevy::text::LetterSpacing;
use bevy::ui::{BoxShadow, ShadowStyle};
use bevy_ui_foundation::numeric::VelocitySmoother;
use bevy_ui_foundation::{AnyUiElement, ParentElement, ScrollAxis, ScrollView};

/// Width of the context-menu action sheet in logical pixels
/// (`_ContextMenuSheetState._kMenuWidth`).
pub const CUPERTINO_CONTEXT_MENU_WIDTH_DP: f32 = 250.0;

/// Corner radius of the context-menu action sheet in logical pixels.
pub const CUPERTINO_CONTEXT_MENU_CORNER_RADIUS_DP: f32 = 13.0;

/// Minimum height of a single context-menu action in logical pixels
/// (`_CupertinoContextMenuActionState._kButtonHeight`).
pub const CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP: f32 = 43.0;

/// Stacking order of the context-menu overlay.
pub const CUPERTINO_CONTEXT_MENU_Z_INDEX: i32 = 1_000;

/// Action-sheet background (`CupertinoContextMenu.kBackgroundColor`).
pub const CUPERTINO_CONTEXT_MENU_BACKGROUND: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xF1, 0xF1, 0xF1),
        Color::srgb_u8(0x21, 0x21, 0x22),
    );

/// Hairline colour between context-menu actions.
pub const CUPERTINO_CONTEXT_MENU_SEPARATOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xA9, 0xA9, 0xAF),
        Color::srgb_u8(0x57, 0x58, 0x5A),
    );

/// Opacity of the modal scrim behind the context menu.
pub const CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY: f32 = 0.4;

/// RGB of the modal barrier (`_kModalBarrierColor`, `0x6604040F`): the
/// colour is `#04040F` and the alpha byte `0x66` is
/// [`CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY`] (≈ 0.4).
pub const CUPERTINO_CONTEXT_MENU_BARRIER_RGB: (u8, u8, u8) = (0x04, 0x04, 0x0F);

/// Barrier colour at `alpha` (the modal scrim fill; the Flutter route's
/// 5 dp backdrop blur stays deferred, so the barrier is colour + alpha
/// only).
pub(super) fn context_menu_barrier_color(alpha: f32) -> Color {
    let (r, g, b) = CUPERTINO_CONTEXT_MENU_BARRIER_RGB;
    Color::srgba(
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        alpha,
    )
}

/// Duration of the long-press preview phase (`_previewLongPressTimeout`,
/// 800 ms): the child grows towards [`CUPERTINO_CONTEXT_MENU_OPEN_SCALE`]
/// before the action sheet appears.
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_SECS: f32 = 0.8;

/// Duration of the modal popup transition (`_kModalPopupTransitionDuration`,
/// 335 ms) that scales/fades the preview and the sheet in (and reverses on
/// dismiss).
pub const CUPERTINO_CONTEXT_MENU_POPUP_SECS: f32 = 0.335;

/// Total staged open time in seconds (800 ms preview + 335 ms popup).
pub const CUPERTINO_CONTEXT_MENU_TOTAL_SECS: f32 =
    CUPERTINO_CONTEXT_MENU_PREVIEW_SECS + CUPERTINO_CONTEXT_MENU_POPUP_SECS;

/// Fraction of the overall animation at which the popup phase begins
/// (`CupertinoContextMenu.animationOpensAt`, 800 / 1135 ≈ 0.705).
pub const CUPERTINO_CONTEXT_MENU_ANIMATION_OPENS_AT: f32 =
    CUPERTINO_CONTEXT_MENU_PREVIEW_SECS / CUPERTINO_CONTEXT_MENU_TOTAL_SECS;

/// Scale the child/preview grows to while the context menu opens
/// (`_kOpenScale`).
pub const CUPERTINO_CONTEXT_MENU_OPEN_SCALE: f32 = 1.15;

/// Blur sigma applied behind the opened preview (`ImageFilter.blur` in
/// `_openContextMenu`).
///
/// Real backdrop blur is explicitly deferred by the spec clarification
/// (calibrated translucent alpha fills instead), and Bevy UI nodes have no
/// backdrop-blur filter, so this constant is kept for parity/documentation
/// only; the calibrated scrim alpha
/// ([`CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY`]) stands in for it. Do not wire
/// GPU backdrop blur to this value.
pub const CUPERTINO_CONTEXT_MENU_BLUR_SIGMA: f32 = 5.0;

/// Hold time at which Flutter's tap recognizer accepts the press.
///
/// During the preview (`_midpoint = animationOpensAt / 2`, i.e. half of the
/// 800 ms preview): releasing before this reverses the preview, releasing
/// at or after it lets the decoy finish and the menu opens.
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS: f32 =
    CUPERTINO_CONTEXT_MENU_PREVIEW_SECS / 2.0;

/// Smallest child scale while swipe-dragging the open menu
/// (`_ContextMenuRouteStaticState._kMinScale`): reaching it on release
/// dismisses the menu.
pub const CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE: f32 = 0.8;

/// Child scale at or below which the action sheet fades/scales out during a
/// swipe drag (`_ContextMenuRouteStaticState._kSheetScaleThreshold`).
pub const CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD: f32 = 0.9;

/// Padding/damping of the open-menu drag translation
/// (`_ContextMenuRouteStaticState._kPadding` / `_kDamping`).
///
/// Horizontal and upward movement is damped to at most this many
/// logical pixels.
pub const CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP: f32 = 20.0;

/// Damping divisor of the open-menu drag translation
/// (`_ContextMenuRouteStaticState._kDamping`).
pub const CUPERTINO_CONTEXT_MENU_DRAG_DAMPING: f32 = 400.0;

/// Duration of the spring-back after a non-dismissing swipe release
/// (`_ContextMenuRouteStaticState._kMoveControllerDuration`, elastic-in).
pub const CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS: f32 = 0.6;

/// Duration over which the sheet fades/scales out while the drag scale is at
/// or below [`CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD`]
/// (`_sheetController` forward duration, 100 ms).
pub const CUPERTINO_CONTEXT_MENU_DRAG_SHEET_FADE_SECS: f32 = 0.1;

/// Duration over which the sheet fades/scales back in after the drag scale
/// rises above [`CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD`]
/// (`_sheetController` reverse duration, 300 ms).
pub const CUPERTINO_CONTEXT_MENU_DRAG_SHEET_RETURN_SECS: f32 = 0.3;

/// Minimum vertical fling velocity in logical pixels per second for a
/// swipe release to count as a fling (Flutter's `kMinFlingVelocity`).
///
/// A downward fling dismisses, an upward fling springs back home.
pub const CUPERTINO_CONTEXT_MENU_MIN_FLING_VELOCITY_DP_S: f32 = 50.0;

/// Duration of the fling pre-phase before a swipe dismissal continues.
///
/// Flutter sets `_moveController.duration` to 64 ms on pan end
/// (`cupertino/context_menu.dart:1135`): the content first animates
/// a short extra distance, then the route dismisses.
pub const CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS: f32 = 0.064;

/// Extra downward travel played during the fling pre-phase
/// (`_moveAnimation.value.dy + 100.0`, `cupertino/context_menu.dart:1122`).
pub const CUPERTINO_CONTEXT_MENU_FLING_EXTRA_DY_DP: f32 = 100.0;

/// Corner radius the preview surface clips to once fully opened.
///
/// `_previewBorderRadiusRatio` 12.0, scaled by the popup animation
/// value (`cupertino/context_menu.dart:33,461`): the radius stays zero
/// through the preview phase and grows with the popup phase
/// (`Interval(animationOpensAt, 1.0)` in the documented builder,
/// `cupertino/context_menu.dart:167-171`).
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP: f32 = 12.0;

/// Weight of the opening pause in Flutter's preview rect tween.
///
/// `beginPause = 1.0` (`cupertino/context_menu.dart:672`): the decoy
/// holds its rest rect for this share of the preview before it grows.
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT: f32 = 1.0;

/// Weight of the `easeOutSine` growth segment of the preview tween.
///
/// `openAnimationLength = 5.0` (`cupertino/context_menu.dart:673`):
/// together with
/// [`CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT`] this puts the
/// pause at `1 / (1 + 5)` of the 800 ms preview (≈133 ms).
///
/// The third segment's end pause (`2.5125`, `:675-678`) belongs to the
/// combined timeline after the preview, where the popup phase already
/// drives the route, so the preview scale is complete at the preview
/// end.
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_OPEN_WEIGHT: f32 = 5.0;

/// Alpha byte of the preview end box shadow (`0x40` in `0x40000000`,
/// `cupertino/context_menu.dart:49-51`).
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_ALPHA: f32 = 64.0 / 255.0;

/// Blur radius of the preview end box shadow (`10.0`,
/// `cupertino/context_menu.dart:50`).
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_BLUR_DP: f32 = 10.0;

/// Spread radius of the preview end box shadow (`0.5`,
/// `cupertino/context_menu.dart:50`).
pub const CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_SPREAD_DP: f32 = 0.5;

/// Smallest scale the opened preview may grow to
/// (`_kMinScaleFactor` 1.02, `cupertino/context_menu.dart:28`).
///
/// The safe-area-aware open scale is clamped into
/// `1.02..=CUPERTINO_CONTEXT_MENU_OPEN_SCALE`.
pub const CUPERTINO_CONTEXT_MENU_MIN_OPEN_SCALE: f32 = 1.02;

/// Pressed fill of a context-menu action row
/// (`_kBackgroundColorPressed`: `0xFFDDDDDD` light, `0xFF3F3F40`
/// dark, `cupertino/context_menu_action.dart:52-55`).
pub const CUPERTINO_CONTEXT_MENU_PRESSED_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xDD, 0xDD, 0xDD),
        Color::srgb_u8(0x3F, 0x3F, 0x40),
    );

/// Marker on the preview surface wrapping the anchor's preview content.
///
/// The surface carries the animated radius-12 clip and end `BoxShadow`
/// (`0x40000000`, blur 10, spread 0.5,
/// `cupertino/context_menu.dart:49-51,717-720`).
///
/// Both start at zero and grow in (shadow over the preview phase,
/// radius over the popup phase) instead of painting at full strength
/// from the first frame, like Flutter's decoy decoration tween and
/// preview builder.
///
/// The surface also carries the preview scale/drag transform.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoContextMenuPreviewSurface;

/// Marker on the foundation `ScrollView` root wrapping the action
/// sheet's rows (Flutter's sheet is a scrollable column,
/// `cupertino/context_menu.dart:1346-1400`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoContextMenuSheetScrollView;

/// Which authored base size a [`CupertinoContextMenuScaledText`]
/// entity re-derives its font size from on a Dynamic Type change
/// (CUP-22).
///
/// It mirrors the `CupertinoButtonLabel` binding in `button_sync.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum CupertinoContextMenuTextKind {
    /// The preview label, bound to the theme `text` style
    /// (`cupertino/text_theme.dart`, inherited by the preview child
    /// under the ambient `DefaultTextStyle`).
    Preview,
    /// An action row label, bound to the 16 pt action style
    /// (`cupertino/context_menu_action.dart:57-64`).
    ActionLabel,
    /// A trailing action icon glyph, bound to its 21 pt spawn size.
    ActionIcon,
}

/// Live Dynamic-Type binding of a context-menu text entity (CUP-22).
///
/// Spawned on the preview label and on every action row label/icon
/// only.
///
/// The portal subtree lives outside the anchor's ECS ancestry
/// (the sheet is window-rooted), so the marker carries the anchor
/// entity whose subtree the step system resolves
/// `TextScaleInputs::factor(anchor, theme)` against.
///
/// The query writes the marked entities' `TextFont` directly instead
/// of walking the sheet hierarchy, whose `ScrollView` content
/// wrapper broke the former row lookup, and the preview surface
/// (which carries no `TextFont`) is never mistaken for the label.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CupertinoContextMenuScaledText {
    /// The context-menu anchor resolving the text-scale factor.
    pub(super) anchor: Entity,
    /// The bound base-size kind.
    pub(super) kind: CupertinoContextMenuTextKind,
}

/// Fallback screen height in logical pixels used to normalise the swipe
/// scale (`MediaQuery.height` in Flutter) when no layout pass has run yet
/// (headless hosts).
///
/// It mirrors the sheet drag fallback.
pub const CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP: f32 = 800.0;

// ── CupertinoContextMenu ────────────────────────────────────────────────

/// Spawn closure behind the Flutter `CupertinoContextMenu.builder`
/// (`cupertino/context_menu.dart:136-142,233-248,334`).
///
/// It builds the preview subtree under the preview surface and returns
/// its root.
///
/// The `f32` is the overall opening animation value in `0.0..=1.0`
/// Flutter passes as its `Animation<double>`; the Bevy spawn is
/// one-shot at the closed state, so hosts receive `0.0` here and sync
/// live animation through queries on [`CupertinoContextMenuState`]
/// instead of respawning — the ECS adaptation the other
/// spawn-closure builders in this crate use.
pub type CupertinoContextMenuPreviewBuilderFn =
    dyn Fn(&mut Commands, Entity, f32) -> Entity + Send + Sync + 'static;

/// Host preview builder of a [`CupertinoContextMenu`] (CUP-23).
///
/// Wraps the spawn closure in a `Clone`/`PartialEq` newtype the way
/// [`CupertinoWidgetContent::Element`](crate::components::content::CupertinoWidgetContent::Element)
/// carries its factory.
#[derive(Clone)]
pub struct CupertinoContextMenuPreviewBuilder(pub Arc<CupertinoContextMenuPreviewBuilderFn>);

impl fmt::Debug for CupertinoContextMenuPreviewBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CupertinoContextMenuPreviewBuilder(..)")
    }
}

impl PartialEq for CupertinoContextMenuPreviewBuilder {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Input that opens a [`CupertinoContextMenu`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoContextMenuTrigger {
    /// Open on a long press only (the default, like Flutter).
    #[default]
    LongPress,
    /// Open on a secondary (right) click only.
    SecondaryClick,
    /// Open on either gesture.
    ///
    /// (Explicit opt-in only: Flutter's `CupertinoContextMenu` has no
    /// secondary-click trigger at all,
    /// `cupertino/context_menu.dart:389-393` registers tap/long-press
    /// recognizers only, so the desktop secondary click this crate
    /// offers stays opt-in rather than the default).
    Both,
}

impl CupertinoContextMenuTrigger {
    /// Every trigger in stable declaration order.
    pub const ALL: [Self; 3] = [Self::LongPress, Self::SecondaryClick, Self::Both];

    /// Returns `true` when a long press opens the menu.
    #[must_use]
    pub const fn opens_on_long_press(self) -> bool {
        matches!(self, Self::LongPress | Self::Both)
    }

    /// Returns `true` when a secondary click opens the menu.
    #[must_use]
    pub const fn opens_on_secondary_click(self) -> bool {
        matches!(self, Self::SecondaryClick | Self::Both)
    }
}

/// One action row of a [`CupertinoContextMenu`].
///
/// The component stays on the spawned row entity and carries the Flutter
/// styling flags: a default action is emphasised (semibold), a destructive
/// action is painted in `destructiveRed`, and an optional trailing icon sits at
/// the row's end.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoContextMenuAction {
    /// Visible action text.
    pub label: String,
    /// Arbitrary child content (Flutter's `child: Widget`,
    /// `cupertino/context_menu_action.dart:20,27-28`).
    ///
    /// `None` (the default) renders the legacy `label` text, `Some`
    /// replaces it at spawn (CUP-23, the shared
    /// [`CupertinoWidgetContent`] slot the button uses).
    ///
    /// The label remains the semantic fallback for non-text content.
    pub content: Option<CupertinoWidgetContent>,
    /// Whether the action gets the emphasised default style.
    pub is_default_action: bool,
    /// Whether the action gets the destructive red style.
    pub is_destructive_action: bool,
    /// Optional trailing icon glyph.
    pub trailing_icon: Option<CupertinoIcon>,
    /// Whether the action ignores activation.
    pub disabled: bool,
}

impl CupertinoContextMenuAction {
    /// Creates a plain action with a text label.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            content: None,
            is_default_action: false,
            is_destructive_action: false,
            trailing_icon: None,
            disabled: false,
        }
    }

    /// Sets arbitrary child content replacing the label text
    /// (Flutter's `child: Widget`,
    /// `cupertino/context_menu_action.dart:27-28`, CUP-23).
    #[must_use]
    pub fn content(mut self, content: CupertinoWidgetContent) -> Self {
        self.content = Some(content);
        self
    }

    /// Sets arbitrary child content replacing the label text
    /// (Flutter's action `child: Widget` parameter name,
    /// `cupertino/context_menu_action.dart:27-28`, CUP-23).
    ///
    /// An alias of [`Self::content`].
    #[must_use]
    pub fn child(self, content: CupertinoWidgetContent) -> Self {
        self.content(content)
    }

    /// Marks the action as the emphasised default.
    #[must_use]
    pub const fn default_action(mut self) -> Self {
        self.is_default_action = true;
        self
    }

    /// Marks the action as destructive.
    #[must_use]
    pub const fn destructive(mut self) -> Self {
        self.is_destructive_action = true;
        self
    }

    /// Sets the trailing icon.
    #[must_use]
    pub const fn trailing_icon(mut self, icon: CupertinoIcon) -> Self {
        self.trailing_icon = Some(icon);
        self
    }

    /// Sets the disabled state.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Resolves the label and icon colour of the action.
    ///
    /// Default wins over destructive: Flutter checks
    /// `isDefaultAction` first (label colour, semibold) and only
    /// falls to `destructiveRed` for a non-default destructive
    /// action (`cupertino/context_menu_action.dart:88-98`).
    #[must_use]
    pub const fn text_color(&self) -> CupertinoDynamicColor {
        if self.is_default_action {
            CupertinoColors::LABEL
        } else if self.is_destructive_action {
            CupertinoColors::DESTRUCTIVE_RED
        } else {
            CupertinoColors::LABEL
        }
    }

    /// Resolves the label font weight of the action.
    #[must_use]
    pub const fn font_weight(&self) -> u16 {
        if self.is_default_action { 600 } else { 400 }
    }
}

/// A long-press / secondary-click context menu and its builder.
///
/// Spawning creates an anchor surface, an optional preview (legacy
/// label, arbitrary `preview_content`/`child`, or host
/// `preview_builder`), and a hidden
/// [`crate::foundation::OverlayPortal`] holding the action sheet.
///
/// The portal is spawned at the window root (Flutter pushes the menu
/// route on the root navigator), so its barrier covers the whole
/// viewport rather than the anchor's parent box; the step system
/// despawns it once its anchor is gone.
///
/// Opening and closing only mutate the portal's `open` flag, so the
/// menu stays a plain ECS subtree and works headless.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoContextMenu {
    /// Action rows shown in the sheet.
    pub actions: Vec<CupertinoContextMenuAction>,
    /// Optional preview text rendered inside the anchor.
    pub preview: Option<String>,
    /// Arbitrary preview content (Flutter's `child: Widget`,
    /// `cupertino/context_menu.dart:125,338-348`).
    ///
    /// `None` (the default) renders the legacy `preview` text, `Some`
    /// replaces it at spawn (CUP-23).
    ///
    /// An explicit child keeps its natural size: the legacy 44 dp
    /// anchor minimum below is not imposed on it (Flutter's closed
    /// menu "acts like a Container, i.e. it does not constrain its
    /// child's size", `:345-348`).
    pub preview_content: Option<CupertinoWidgetContent>,
    /// Host preview builder (Flutter's `CupertinoContextMenu.builder`,
    /// `cupertino/context_menu.dart:136-142,233-248,334`).
    ///
    /// `None` (the default) renders `preview_content`/`preview` under
    /// the default animated preview surface.
    ///
    /// `Some` replaces both at spawn and, like Flutter's builder
    /// constructor, overwrites the default surface animation: the step
    /// system scales/translates the preview surface as usual but no
    /// longer tweens its radius-12 clip or end shadow onto the builder
    /// subtree (the builder owns its decoration, as in Flutter's
    /// documented builder examples, `:160-207`).
    ///
    /// A builder keeps its natural size (no legacy 44 dp anchor
    /// minimum unless `anchor_min_size_44` opts in).
    pub preview_builder: Option<CupertinoContextMenuPreviewBuilder>,
    /// Tri-state override of the legacy 44 dp anchor minimum
    /// (`CUPERTINO_BUTTON_MIN_SIZE_DP`).
    ///
    /// `None` (the default) keeps the comfort default.
    ///
    /// The minimum applies to the string / no-preview anchor only,
    /// while explicit `preview_content`/`preview_builder` children
    /// keep their natural size (Flutter's closed menu does not
    /// constrain its child, `cupertino/context_menu.dart:345-348`).
    ///
    /// `Some(true)` imposes the 44 dp minimum on any anchor (opt-in
    /// for arbitrary children).
    ///
    /// `Some(false)` never imposes it.
    pub anchor_min_size_44: Option<bool>,
    /// Gestures that open the menu.
    pub trigger: CupertinoContextMenuTrigger,
    /// Whether the menu ignores open gestures.
    pub disabled: bool,
    /// Action-sheet width in logical pixels.
    pub width: f32,
    /// Whether opening requests a Heavy haptic tick from the host
    /// (Flutter's `enableHapticFeedback`, default `false`:
    /// `context_menu.dart:126,362,398-399`).
    pub enable_haptic_feedback: bool,
}

impl CupertinoContextMenu {
    /// Creates a context menu from its actions.
    ///
    /// Flutter asserts `actions.isNotEmpty`
    /// (`cupertino/context_menu.dart:340`); the same `debug_assert`
    /// guards construction here (and again at spawn for
    /// struct-literal builds), so empty menus fail loudly in debug
    /// hosts instead of rendering an empty sheet.
    #[must_use]
    pub fn new(actions: impl IntoIterator<Item = CupertinoContextMenuAction>) -> Self {
        let actions: Vec<CupertinoContextMenuAction> = actions.into_iter().collect();
        debug_assert!(
            !actions.is_empty(),
            "CupertinoContextMenu requires at least one action"
        );
        Self {
            actions,
            preview: None,
            preview_content: None,
            preview_builder: None,
            anchor_min_size_44: None,
            trigger: CupertinoContextMenuTrigger::LongPress,
            disabled: false,
            width: CUPERTINO_CONTEXT_MENU_WIDTH_DP,
            enable_haptic_feedback: false,
        }
    }

    /// Sets the preview label rendered inside the anchor.
    #[must_use]
    pub fn preview(mut self, preview: impl Into<String>) -> Self {
        self.preview = Some(preview.into());
        self
    }

    /// Sets arbitrary preview content rendered inside the anchor
    /// (Flutter's `child: Widget`, `cupertino/context_menu.dart:125`;
    /// CUP-23).
    ///
    /// Replaces the `preview` text at spawn. The adapter-spawned
    /// `Text` variant binds the preview style and carries the same
    /// live-scale marker as the legacy preview text (CUP-22);
    /// entity/element/image subtrees stay host-owned and unmarked.
    #[must_use]
    pub fn preview_content(mut self, content: CupertinoWidgetContent) -> Self {
        self.preview_content = Some(content);
        self
    }

    /// Sets arbitrary preview content rendered inside the anchor
    /// (Flutter's simple-constructor `child: Widget` parameter name,
    /// `cupertino/context_menu.dart:125`, CUP-23).
    ///
    /// An alias of [`Self::preview_content`].
    #[must_use]
    pub fn child(self, content: CupertinoWidgetContent) -> Self {
        self.preview_content(content)
    }

    /// Sets the host preview builder (Flutter's
    /// `CupertinoContextMenu.builder`, `cupertino/context_menu.dart:136-142,334`;
    /// CUP-23).
    ///
    /// The closure builds the preview subtree under the preview surface
    /// at spawn (receiving the closed-state overall progress `0.0`),
    /// replaces `preview_content`/`preview`, and overwrites the default
    /// surface decoration tween like Flutter's builder constructor; the
    /// surface still carries the scale/drag transform.
    #[must_use]
    pub fn preview_builder(
        mut self,
        builder: impl Fn(&mut Commands, Entity, f32) -> Entity + Send + Sync + 'static,
    ) -> Self {
        self.preview_builder = Some(CupertinoContextMenuPreviewBuilder(Arc::new(builder)));
        self
    }

    /// Overrides the legacy 44 dp anchor minimum (see the
    /// `anchor_min_size_44` field).
    ///
    /// `true` imposes it on any anchor (opt-in for arbitrary
    /// children), `false` never imposes it; the default keeps it on
    /// the string/no-preview anchor only.
    #[must_use]
    pub const fn anchor_min_size_44(mut self, apply: bool) -> Self {
        self.anchor_min_size_44 = Some(apply);
        self
    }

    /// Appends one action.
    #[must_use]
    pub fn action(mut self, action: CupertinoContextMenuAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Sets the gesture that opens the menu.
    #[must_use]
    pub const fn trigger(mut self, trigger: CupertinoContextMenuTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    /// Sets the disabled state.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the action-sheet width in logical pixels.
    #[must_use]
    pub const fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Opts in to the Heavy haptic tick on open (Flutter
    /// `enableHapticFeedback`, default off).
    #[must_use]
    pub const fn enable_haptic_feedback(mut self, enable: bool) -> Self {
        self.enable_haptic_feedback = enable;
        self
    }

    /// Spawns the context menu under `parent` and returns the anchor entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of anchor, preview, portal, and action sheet"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        debug_assert!(
            !self.actions.is_empty(),
            "CupertinoContextMenu requires at least one action"
        );
        let mut detector = GestureDetector::new().opaque();
        // CUP-23: the legacy 44 dp anchor minimum is opt-in for
        // arbitrary children — an explicit `preview_content`/
        // `preview_builder` keeps its natural size (Flutter's closed
        // menu constrains nothing, `cupertino/context_menu.dart:345-348`);
        // the string/no-preview anchor keeps its 44 dp tap target.
        // `anchor_min_size_44` overrides that default either way.
        let impose_anchor_min_size = self
            .anchor_min_size_44
            .unwrap_or_else(|| self.preview_content.is_none() && self.preview_builder.is_none());
        if impose_anchor_min_size {
            detector =
                detector.min_size_px(CUPERTINO_BUTTON_MIN_SIZE_DP, CUPERTINO_BUTTON_MIN_SIZE_DP);
        }
        detector = detector
            .align_items(AlignItems::Center)
            .justify_content(JustifyContent::Center);
        let anchor = detector.spawn_into(commands, Some(parent));

        // Explicit text content is the accessible name when present
        // (it replaces the preview text), then the preview text.
        let semantic_label = self
            .preview_content
            .as_ref()
            .and_then(CupertinoWidgetContent::semantic_label)
            .or(self.preview.as_deref())
            .unwrap_or("Context menu");
        let mut anchor_entity = commands.entity(anchor);
        anchor_entity.insert((
            self.clone(),
            UiTransform::IDENTITY,
            button_semantics(Some(semantic_label), self.disabled),
        ));
        if self.disabled {
            anchor_entity.insert(InteractionDisabled);
        } else {
            anchor_entity.insert(TabIndex(0));
        }

        // The preview element: the transition scales/translates this entity
        // (Flutter scales only the child), never the anchor surface around
        // it, so a stretched anchor (full-width gallery card) does not grow
        // into a screen-spanning block when the menu opens. The scaled
        // entity is a surface node (radius-12 clip + end box shadow,
        // like Flutter's decoy container) holding the preview text;
        // without the clip the scaled glyph would paint square corners
        // over neighbouring content.
        let preview_entity = (self.preview.is_some()
            || self.preview_content.is_some()
            || self.preview_builder.is_some())
        .then(|| {
            let surface = commands
                .spawn((
                    CupertinoContextMenuPreviewSurface,
                    Node {
                        // Zero at spawn: the step system grows the
                        // radius over the popup phase (Flutter's
                        // `12 * animation.value` preview clip) instead
                        // of painting the end radius from frame 0.
                        border_radius: BorderRadius::all(Val::Px(0.0)),
                        overflow: Overflow::clip(),
                        ..Node::default()
                    },
                    // Zero at spawn for the same reason: the end shadow
                    // (`0x40000000`, blur 10, spread 0.5) tweens in over
                    // the preview phase (`DecorationTween` over
                    // `Interval(0, animationOpensAt)`,
                    // `cupertino/context_menu.dart:713-720`).
                    BoxShadow(vec![ShadowStyle {
                        color: Color::srgba(0.0, 0.0, 0.0, 0.0),
                        x_offset: Val::Px(0.0),
                        y_offset: Val::Px(0.0),
                        spread_radius: Val::Px(0.0),
                        blur_radius: Val::Px(0.0),
                    }]),
                    Pickable::IGNORE,
                    ChildOf(anchor),
                ))
                .id();
            if let Some(builder) = &self.preview_builder {
                // CUP-23: Flutter's `CupertinoContextMenu.builder`
                // (`cupertino/context_menu.dart:136-142,730-735`):
                // the host subtree replaces the default preview and
                // owns its decoration. The surface still carries
                // the scale/drag transform (Flutter's decoy rect),
                // but the step system skips the radius/shadow
                // tween for builder previews
                // (`has_custom_preview_builder`), mirroring the
                // builder path's missing default `Container`.
                let _built = (builder.0)(commands, surface, 0.0);
            } else if let Some(content) = &self.preview_content {
                // CUP-23: arbitrary child under the same preview
                // surface (radius/shadow/scale animation unchanged).
                // Text/icon variants take the preview text style;
                // entity/element/image spawn verbatim. The
                // adapter-spawned `Text` variant binds the preview
                // style, so it carries the legacy preview label's
                // live-scale marker (CUP-22); the other variants
                // stay host-owned and unmarked.
                let spawned = content.spawn_into_styled(
                    commands,
                    surface,
                    theme,
                    &theme.text_theme.text,
                    theme.scaled_style_size(&theme.text_theme.text),
                    CupertinoColors::LABEL,
                );
                if matches!(content, CupertinoWidgetContent::Text(_)) {
                    commands
                        .entity(spawned)
                        .insert(CupertinoContextMenuScaledText {
                            anchor,
                            kind: CupertinoContextMenuTextKind::Preview,
                        });
                }
            } else if let Some(preview) = &self.preview {
                let entity = commands
                    .spawn((
                        Text::new(preview.clone()),
                        TextFont {
                            font: theme.text_theme.text.font_source(),
                            font_size: FontSize::Px(
                                theme.scaled_style_size(&theme.text_theme.text),
                            ),
                            weight: FontWeight(theme.text_theme.text.font_weight),
                            style: theme.text_theme.text.font_style.unwrap_or_default(),
                            font_features: theme
                                .text_theme
                                .text
                                .font_features
                                .clone()
                                .unwrap_or_default(),
                            font_variations: theme.text_theme.text.resolved_font_variations(),
                            ..TextFont::default()
                        },
                        // The preview binds the theme `text` style; its
                        // tracking (-0.41, `cupertino/text_theme.dart:23`)
                        // rides along. In Flutter the preview is the
                        // user's child under the ambient `DefaultTextStyle`
                        // (`CupertinoApp` installs `textTheme.textStyle`,
                        // `cupertino/app.dart:597`).
                        LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                        Node::default(),
                        Pickable::IGNORE,
                        ChildOf(surface),
                        // CUP-22: the label (not its surface parent, which
                        // carries no `TextFont`) is the live-scale target.
                        CupertinoContextMenuScaledText {
                            anchor,
                            kind: CupertinoContextMenuTextKind::Preview,
                        },
                    ))
                    .id();
                commands.entity(entity).insert((
                    CupertinoTextColor(CupertinoColors::LABEL),
                    TextColor(Color::NONE),
                ));
            }
            surface
        });

        let mut portal_builder = OverlayPortalBuilder::new()
            .open(false)
            .dismiss_on_scrim(true)
            .dismiss_on_escape(true);
        {
            let style = portal_builder.style_mut();
            style.position_type = PositionType::Absolute;
            style.left = Val::Px(0.0);
            style.top = Val::Px(0.0);
            style.width = Val::Percent(100.0);
            style.height = Val::Percent(100.0);
            // No flex centring: the sheet is an absolutely positioned
            // child whose `left`/`top` the step system writes from the
            // anchor rect + safe-area clamp (Flutter's
            // `_ContextMenuAlignedChildrenDelegate` positioning,
            // `cupertino/context_menu.dart:1445-1542`), consumed by the
            // same frame's layout pass.
            style.z_index = Some(ZIndex(CUPERTINO_CONTEXT_MENU_Z_INDEX));
            style.background = Some(context_menu_barrier_color(
                CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY,
            ));
        }
        // Window-rooted, like Flutter's root-navigator route: the barrier
        // (100% x 100% of the viewport) must cover the whole window, not
        // merely the anchor's parent box.
        let portal = portal_builder.spawn_into(commands, None);
        // The portal node is the context-menu scrim (outside taps
        // dismiss): it announces `menuDismissLabel`.
        commands
            .entity(portal)
            .insert(CupertinoLocalizationLabel::menu_dismiss());

        let sheet = commands
            .spawn((
                Node {
                    // Absolute placement: `left`/`top` are rewritten by
                    // the step system every painted frame (final
                    // beside-the-preview rect + popup slide + drag);
                    // the `UiTransform` on this node only carries the
                    // sheet scale around its alignment pivot.
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(self.width),
                    max_height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    border_radius: BorderRadius::all(Val::Px(
                        CUPERTINO_CONTEXT_MENU_CORNER_RADIUS_DP,
                    )),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                CupertinoBgColor(CUPERTINO_CONTEXT_MENU_BACKGROUND),
                UiTransform::IDENTITY,
                ChildOf(portal),
            ))
            .id();

        // The action rows live in a foundation vertical ScrollView so
        // long action lists scroll instead of overflowing the
        // portal; the sheet card itself (radius clip, background,
        // scale/opacity animation target) stays the outer node.
        {
            let scroll_actions = self.actions.clone();
            let scroll_theme = theme.clone();
            let mut scroll_view = ScrollView::new(ScrollAxis::Vertical).show_scrollbar(false);
            scroll_view.style_mut().width = Val::Percent(100.0);
            scroll_view.style_mut().flex_shrink = 1.0;
            let element = AnyUiElement::from_fn(move |commands, parent| {
                let Some(parent) = parent else {
                    return Entity::PLACEHOLDER;
                };
                for (index, action) in scroll_actions.iter().enumerate() {
                    spawn_context_menu_action(
                        commands,
                        parent,
                        portal,
                        anchor,
                        action,
                        &scroll_theme,
                        index == 0,
                    );
                }
                parent
            });
            let scroll_root = scroll_view.child(element).spawn_into(commands, Some(sheet));
            commands
                .entity(scroll_root)
                .insert(CupertinoContextMenuSheetScrollView);
        }

        commands.entity(anchor).insert(CupertinoContextMenuState {
            portal,
            sheet,
            preview: preview_entity,
            has_custom_preview_builder: self.preview_builder.is_some(),
            timeline: 0.0,
            closing: false,
            preview_hold: false,
            portal_shown: false,
            drag_offset: Vec2::ZERO,
            drag_scale: 1.0,
            drag_velocity_y: 0.0,
            drag_velocity_smoother: VelocitySmoother::new(),
            drag_max_distance: CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP,
            sheet_drag_factor: 1.0,
            sheet_slide_offset: Vec2::ZERO,
            sheet_placement_offset: Vec2::ZERO,
            open_scale: CUPERTINO_CONTEXT_MENU_OPEN_SCALE,
            drag: MenuDrag::Idle,
        });
        commands.entity(anchor).observe(on_context_menu_activated);
        commands.entity(anchor).observe(on_context_menu_long_press);
        commands
            .entity(anchor)
            .observe(on_context_menu_secondary_click);
        // Preview-on-hold (Flutter's decoy starts at tap-down, well before
        // the long-press recognizer accepts).
        commands.entity(anchor).observe(on_context_menu_tap_down);
        commands
            .entity(anchor)
            .observe(on_context_menu_pointer_move);
        commands.entity(anchor).observe(on_context_menu_tap_up);
        commands
            .entity(anchor)
            .observe(on_context_menu_tap_cancelled);
        // Swipe-to-dismiss pan on the open modal content (portal subtree),
        // resolved back to the anchor through the owner marker below.
        commands
            .entity(portal)
            .insert(ContextMenuPortalOwner { anchor });
        commands.entity(portal).observe(on_context_menu_drag_start);
        commands.entity(portal).observe(on_context_menu_drag);
        commands.entity(portal).observe(on_context_menu_drag_end);

        anchor
    }
}

/// Phase of a [`CupertinoContextMenu`] staged open/close transition.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoContextMenuPhase {
    /// Fully closed and unmounted.
    #[default]
    Closed,
    /// Long-press preview: the child scales up over
    /// [`CUPERTINO_CONTEXT_MENU_PREVIEW_SECS`]; the sheet is still hidden.
    Preview,
    /// Popup transition: preview and sheet scale/fade in over
    /// [`CUPERTINO_CONTEXT_MENU_POPUP_SECS`].
    Menu,
    /// Fully open.
    Open,
    /// Animating in reverse before the portal is hidden.
    Closing,
}

/// Swipe-drag state of an open [`CupertinoContextMenu`].
///
/// Replaces the former `dragging` / `drag_returning` bool pair (which allowed
/// the illegal both-dragging-and-returning combination) plus its
/// `drag_return_from` / `drag_return_elapsed` companions.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum MenuDrag {
    /// No swipe drag in progress.
    #[default]
    Idle,
    /// A swipe pan is in progress on the open menu.
    Dragging,
    /// A non-dismissing swipe is springing back home.
    Returning {
        /// Drag translation the spring-back started from.
        from: Vec2,
        /// Seconds elapsed in the spring-back.
        elapsed: f32,
    },
    /// A fling release is playing its 64 ms pre-phase (`_onPanEnd`
    /// animates the move controller before dismissing,
    /// `cupertino/context_menu.dart:1116-1179`).
    ///
    /// A downward fling runs `+100 dy` further and then dismisses; an
    /// upward fling runs back to `dy = 0` and stays.
    Flinging {
        /// Drag translation the pre-phase started from.
        from: Vec2,
        /// Vertical translation the pre-phase animates towards
        /// (`from.y + 100` away, `0` back home).
        target_y: f32,
        /// Seconds elapsed in the pre-phase.
        elapsed: f32,
        /// Whether completion continues into the reverse close.
        dismiss: bool,
    },
}

impl MenuDrag {
    /// Returns `true` while a swipe pan is in progress.
    #[must_use]
    pub const fn is_dragging(self) -> bool {
        matches!(self, Self::Dragging)
    }

    /// Returns `true` while a swipe is springing back home.
    #[must_use]
    pub const fn is_returning(self) -> bool {
        matches!(self, Self::Returning { .. })
    }

    /// Returns `true` while a fling pre-phase is running.
    #[must_use]
    pub const fn is_flinging(self) -> bool {
        matches!(self, Self::Flinging { .. })
    }
}

/// Runtime transition state of a [`CupertinoContextMenu`].
///
/// The transition is a single timeline in seconds
/// (`0.0..=CUPERTINO_CONTEXT_MENU_TOTAL_SECS`): the first
/// [`CUPERTINO_CONTEXT_MENU_PREVIEW_SECS`] grow the anchor child
/// towards [`CUPERTINO_CONTEXT_MENU_OPEN_SCALE`], the remaining
/// [`CUPERTINO_CONTEXT_MENU_POPUP_SECS`] scale/fade the sheet in with
/// `easeOutBack`.
///
/// Dismissal from the menu/open phase reverses only the popup
/// segment (335 ms, the sheet uses `easeInBack` on the way out and the
/// preview shrinks concurrently) and then jumps closed (CUP-02); a
/// preview-phase close retraces the preview instead.
///
/// The portal stays mounted until the timeline reaches zero.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "transition flags (closing/hold/shown/custom-builder) are independent Flutter route states"
)]
pub struct CupertinoContextMenuState {
    /// The [`crate::foundation::OverlayPortal`] that owns the action sheet.
    pub portal: Entity,
    /// The action-sheet entity scaled/faded by the transition.
    pub sheet: Entity,
    /// The preview element (the spawned preview label) carrying the preview
    /// scale/drag translation, like Flutter's scaled child.
    ///
    /// `None` when the menu has no preview label; the anchor then
    /// carries the transform.
    pub preview: Option<Entity>,
    /// `true` when the preview was built by the host
    /// [`CupertinoContextMenu::preview_builder`] closure (Flutter's
    /// `CupertinoContextMenu.builder`).
    ///
    /// The surface then carries only the scale/drag transform and the
    /// step system does not tween the default radius-12 clip/end
    /// shadow onto it, because the builder overwrites the default
    /// preview animation (`cupertino/context_menu.dart:233-248,730-735`).
    pub has_custom_preview_builder: bool,
    /// Seconds along the staged timeline (`0.0` closed,
    /// [`CUPERTINO_CONTEXT_MENU_TOTAL_SECS`] fully open).
    pub timeline: f32,
    /// `true` while the timeline is running backwards towards closed.
    pub closing: bool,
    /// `true` while a primary press is held and driving the preview from
    /// tap-down (Flutter's decoy started by `_onTapDown`, before the long
    /// press fires).
    pub preview_hold: bool,
    /// `true` once the portal has been shown for the current opening cycle
    /// (by the long-press/secondary observers or by the step system when the
    /// popup phase begins).
    ///
    /// Distinguishes an external dismiss (Escape / scrim hiding the
    /// portal) from a not-yet-shown preview portal.
    pub portal_shown: bool,
    /// Current swipe-drag translation of the open content (anchor preview
    /// and sheet), already damped like Flutter's `_moveAnimation`.
    pub drag_offset: Vec2,
    /// Child scale factor produced by the current swipe drag (`1.0` at
    /// rest, down to [`CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE`]).
    pub drag_scale: f32,
    /// Swipe-drag state of the open menu.
    pub drag: MenuDrag,
    /// Smoothed vertical drag velocity in logical pixels per second
    /// (positive down), for the fling decision on release.
    pub drag_velocity_y: f32,
    /// Foundation EMA backing [`Self::drag_velocity_y`]; reseeded from
    /// the pub field when it was written directly (see
    /// `record_drag_velocity` in `context_menu_state`).
    pub(super) drag_velocity_smoother: VelocitySmoother,
    /// Screen height the current drag scale is normalised against (the
    /// `MediaQuery.height` equivalent); falls back to
    /// [`CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP`] headless.
    pub drag_max_distance: f32,
    /// Sheet visibility factor driven by the drag (`1.0` visible, `0.0`
    /// faded out while [`Self::drag_scale`] is at/below the sheet
    /// threshold).
    ///
    /// Animated over 100 ms out / 300 ms back like Flutter's
    /// `_sheetController`.
    pub sheet_drag_factor: f32,
    /// Sheet slide translation computed by the step system from the
    /// last layout pass.
    ///
    /// Flutter's sheet rect tween from its
    /// location/orientation-dependent begin rect
    /// (`_getSheetRectBegin`, `cupertino/context_menu.dart:850-874`) to
    /// its final rect during the popup phase, i.e. the remaining
    /// `begin - final` delta scaled by `1 - eased popup progress`;
    /// zero without layout or once the popup completes.
    pub sheet_slide_offset: Vec2,
    /// Sheet placement offset computed by the step system from the
    /// last layout pass.
    ///
    /// The beside-the-preview final centre (Flutter's
    /// `_ContextMenuAlignedChildrenDelegate`,
    /// `cupertino/context_menu.dart:1445-1542`, clamped into the
    /// safe-area bounds) relative to the portal centre; zero without
    /// layout. The sheet node itself is absolutely positioned at that
    /// final rect, so this field is reporting only.
    pub sheet_placement_offset: Vec2,
    /// Safe-area-clamped scale the preview grows to while opening
    /// ([`CUPERTINO_CONTEXT_MENU_MIN_OPEN_SCALE`]..
    /// [`CUPERTINO_CONTEXT_MENU_OPEN_SCALE`]).
    ///
    /// Flutter derives it from
    /// the child rect against the safe-area padding when the route
    /// opens (`_getScaleFactor`, `cupertino/context_menu.dart:436-448`);
    /// the step system refreshes it from layout each frame and it
    /// defaults to the unclamped open scale without layout.
    pub open_scale: f32,
}

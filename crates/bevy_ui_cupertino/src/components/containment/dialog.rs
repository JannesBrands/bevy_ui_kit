//! `CupertinoAlertDialog` and its actions, state, and layout steps.
//!
//! This module defines the alert dialog builder and the components
//! it spawns for the card, text, actions, and dividers. It also
//! holds the dialog geometry constants and the post-layout
//! measurement that stacks two actions when they do not fit.
//!
//! The spring paint system lives in `super::dialog_paint`.
//! Fixed-duration timing helpers live in the `dialog_timing`
//! submodule.

use super::dialog_fonts::{dialog_action_style, dialog_content_style, dialog_title_style};
use super::dialog_metrics::{
    dialog_action_intrinsic_width, dialog_actions_min_height_dp, dialog_clamped_theme,
};
use super::dialog_slide_tap::{set_dialog_divider_orientation, spawn_dialog_action_divider};
use super::modal_slide::{
    ModalActionMarker, ModalSlideContainer, modal_action_at_position, modal_pressed_radius,
    observe_modal_slide_container,
};
use super::shared::{
    CupertinoModalAction, DIALOG_ENTRY_SCALE, ModalBarrierMarker, ModalDismiss, ModalSpringState,
    logical_node_size, resolve_modal_barrier_color, solved_dialog_surface_color,
    spawn_modal_action_button, spawn_modal_scaffold, spawn_modal_text,
};
use crate::foundations::backdrop::cupertino_popup_backdrop_filter;
use crate::foundations::colors::{
    CupertinoColors, CupertinoDynamicColor, CupertinoInterfaceLevelScope,
};
use crate::foundations::localization::CupertinoLocalizationLabel;
use crate::foundations::theme::{CupertinoBgColor, CupertinoBorderColor, CupertinoThemeData};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::text::TextLayoutInfo;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ComputedNode, FlexDirection,
    JustifyContent, Node, Overflow, PositionType, UiRect, UiTransform, Val,
};
use bevy_ui_foundation::numeric::non_negative_or;
use bevy_ui_foundation::{
    AnyUiElement, EasingCurve, IntoUiElement, ParentElement, SafeAreaBase, SafeAreaInsets,
    SafeAreaMinimum, SafeAreaNode, ScrollAxis, ScrollView, SpringScalar, Styled, UiOpacity,
};

use std::time::Duration;

/// Fixed-duration inset-animation timing (CUP-07), split out for
/// the file-size limit; inherent impls on the dialog types.
#[path = "dialog_timing.rs"]
mod dialog_timing;

// ---------------------------------------------------------------------------
// Alert dialogs
// ---------------------------------------------------------------------------

/// Corner radius shared by alert dialogs and action sheets.
pub const DIALOG_CORNER_RADIUS_DP: f32 = 14.0;

/// Effective clip radius of the alert-dialog card surface.
///
/// Flutter's `CupertinoPopupSurface` clips to `Radius.circular(13)`
/// (`cupertino/dialog.dart:577`), one dp inside the nominal
/// [`DIALOG_CORNER_RADIUS_DP`] the Cancel card uses.
pub const DIALOG_CLIP_RADIUS_DP: f32 = 13.0;

/// Width of a regular alert dialog.
pub const DIALOG_WIDTH_DP: f32 = 270.0;

/// Width of an alert dialog in accessibility text sizes.
pub const DIALOG_ACCESSIBILITY_WIDTH_DP: f32 = 310.0;

/// Reference font size Flutter scales to decide the accessibility
/// width switch (`_isInAccessibilityMode` scales a 14 pt reference,
/// `cupertino/dialog.dart:186-193`).
pub const DIALOG_FONT_REFERENCE_SIZE: f32 = 14.0;

/// Largest "regular" text scale before the dialog switches to the
/// accessibility layout (`_kMaxRegularTextScaleFactor`, 1.4).
pub const DIALOG_ACCESSIBILITY_TEXT_SCALE_FACTOR: f32 = 1.4;

/// Vertical spacing between a dialog title and its message.
///
/// Flutter pads the title 1 dp below and the message 1 dp above
/// (`cupertino/dialog.dart:326-337`), for 2 dp total.
pub const DIALOG_TITLE_TO_CONTENT_SPACING_DP: f32 = 2.0;

/// Flutter's actions-section floor constant, in dp.
///
/// The constant is `_kDialogActionsSectionMinHeight` (67.8 dp,
/// excluding dividers; `cupertino/dialog.dart:99`).
///
/// It is NOT a node `min_height` in Flutter. Flutter passes it,
/// plus the 0.3 dp divider (`cupertino/dialog.dart:405-407`), as
/// the `_PriorityColumn` `bottomMinHeight`.
///
/// That column's effective floor is
/// `min(bottomMinHeight, bottomIntrinsic)` when height-constrained
/// (`cupertino/dialog.dart:2705-2706`). When the content fits, the
/// floor is simply `bottomIntrinsic`
/// (`cupertino/dialog.dart:2702-2704`).
///
/// For two horizontal actions, the intrinsic bottom height is the
/// 45 dp action minimum (`_kDialogMinButtonHeight`,
/// `cupertino/dialog.dart:95`) plus the divider: 45.3 dp, not
/// 68.1 dp.
///
/// So the Bevy actions node carries no floor and sizes to its
/// buttons. The content `ScrollView` (the flex shrinker) absorbs
/// any height constraint, mirroring the priority column.
pub const DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP: f32 = 67.8;

/// Returns `true` when the theme's scaled 14 pt reference font crosses
/// Flutter's 1.4 accessibility threshold
/// (`_isInAccessibilityMode`, `cupertino/dialog.dart:186-193`).
#[must_use]
pub fn dialog_is_accessibility_mode(theme: &CupertinoThemeData) -> bool {
    // Compare in scaled-points space, exactly like Flutter:
    // `scale(14.0) > 14.0 * _kMaxRegularTextScaleFactor`.
    DIALOG_FONT_REFERENCE_SIZE * theme.effective_text_scale()
        > DIALOG_FONT_REFERENCE_SIZE * DIALOG_ACCESSIBILITY_TEXT_SCALE_FACTOR
}

/// Resolves the alert-dialog card width for `theme`: 310 dp in
/// accessibility text sizes, 270 dp otherwise
/// (`cupertino/dialog.dart:458-462`).
#[must_use]
pub fn dialog_width_dp(theme: &CupertinoThemeData) -> f32 {
    if dialog_is_accessibility_mode(theme) {
        DIALOG_ACCESSIBILITY_WIDTH_DP
    } else {
        DIALOG_WIDTH_DP
    }
}

/// Returns a clone of `theme` with the text scale clamped to at least 1.0.
///
/// Padding between the dialog card and the screen edge.
pub const DIALOG_EDGE_PADDING_DP: f32 = 20.0;

/// Vertical padding of the dialog overlay around the card: 44 dp.
///
/// Flutter stacks two vertical paddings around the centred card:
///
/// - The `AnimatedPadding` term is
///   `viewInsets + symmetric(horizontal: 40, vertical: 24)`
///   (`cupertino/dialog.dart:445-447`).
/// - A further symmetric vertical [`DIALOG_EDGE_PADDING_DP`]
///   (20 dp) wraps the card itself
///   (`cupertino/dialog.dart:458`).
///
/// The Bevy overlay folds both into its own padding (24 + 20 =
/// 44 dp per edge). It also folds the keyboard inset into its
/// bottom edge on top.
pub const DIALOG_OVERLAY_VERTICAL_PADDING_DP: f32 = 44.0;

/// Minimum height of one dialog action.
pub const DIALOG_ACTION_MIN_HEIGHT_DP: f32 = 45.0;

/// Thickness of the hairline between dialog actions.
pub const DIALOG_DIVIDER_THICKNESS_DP: f32 = 0.3;

/// Font size of a dialog title.
pub const DIALOG_TITLE_FONT_SIZE: f32 = 17.0;

/// Font size of dialog content.
pub const DIALOG_CONTENT_FONT_SIZE: f32 = 13.0;

/// Font size of a dialog action label.
pub const DIALOG_ACTION_FONT_SIZE: f32 = 16.8;

/// Line-height multiplier of the dialog title text style
/// (`_kCupertinoDialogTitleStyle.height`, `cupertino/dialog.dart:41`):
/// each title line is 17 pt × 1.3 dp tall.
pub(super) const DIALOG_TITLE_LINE_HEIGHT_FACTOR: f32 = 1.3;

/// Line-height multiplier of the dialog content text style
/// (`_kCupertinoDialogContentStyle.height`, `cupertino/dialog.dart:51`):
/// each content line is 13 pt × 1.35 dp tall.
pub(super) const DIALOG_CONTENT_LINE_HEIGHT_FACTOR: f32 = 1.35;

/// Translucent frosted fill of alert dialogs and popup surfaces.
pub const DIALOG_SURFACE_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0xF2, 0xF2, 0xF2, 0xCC),
    Color::srgba_u8(0x2D, 0x2D, 0x2D, 0xCC),
);

/// Pressed fill of a dialog action.
pub const DIALOG_ACTION_PRESSED_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgb_u8(0xE1, 0xE1, 0xE1),
    Color::srgb_u8(0x40, 0x40, 0x40),
);

/// Orientation of the action row inside an alert dialog.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoDialogActionOrientation {
    /// Actions share one row with vertical hairlines between them.
    ///
    /// Spawn-time provisional for two actions; the post-layout
    /// measurement in [`step_cupertino_alert_dialogs_system`] flips to
    /// [`Self::Vertical`] when an action's intrinsic width exceeds its
    /// half-row slot (Flutter's `_useHorizontalLayout`,
    /// `cupertino/dialog.dart:2562-2585`).
    #[default]
    Horizontal,
    /// Actions stack vertically with horizontal hairlines.
    Vertical,
}

impl CupertinoDialogActionOrientation {
    /// Every orientation in stable order.
    pub const ALL: [Self; 2] = [Self::Horizontal, Self::Vertical];

    /// Returns `true` for [`Self::Horizontal`].
    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::Horizontal)
    }

    /// Flex direction used by the actions container.
    #[must_use]
    pub const fn flex_direction(self) -> FlexDirection {
        match self {
            Self::Horizontal => FlexDirection::Row,
            Self::Vertical => FlexDirection::Column,
        }
    }
}

/// Flex direction of the actions container for a reading direction:
/// the horizontal row mirrors in RTL (Flutter lays the first slot
/// at the right, `cupertino/dialog.dart:2549-2570`), the vertical
/// stack never does.
const fn dialog_actions_flex_direction(
    orientation: CupertinoDialogActionOrientation,
    rtl: bool,
) -> FlexDirection {
    match orientation {
        CupertinoDialogActionOrientation::Horizontal if rtl => FlexDirection::RowReverse,
        CupertinoDialogActionOrientation::Horizontal => FlexDirection::Row,
        CupertinoDialogActionOrientation::Vertical => FlexDirection::Column,
    }
}

/// Resolves the spawn-time provisional action orientation for
/// `action_count` actions.
///
/// Flutter renders two actions side by side only when both fit
/// their half-row slots. It stacks every other count.
///
/// `_useHorizontalLayout` requires exactly two buttons plus a
/// divider (`cupertino/dialog.dart:2562-2585`).
///
/// Bevy has no intrinsic widths at spawn. Counts above two start
/// vertical here. The two-action case starts horizontal until the
/// post-layout measurement in
/// [`step_cupertino_alert_dialogs_system`] confirms that each action
/// fits its half-row slot.
#[must_use]
pub const fn dialog_action_orientation(action_count: usize) -> CupertinoDialogActionOrientation {
    if action_count <= 2 {
        CupertinoDialogActionOrientation::Horizontal
    } else {
        CupertinoDialogActionOrientation::Vertical
    }
}

/// Marker on the full-screen dialog overlay.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoAlertDialogRoot;

/// Marker on the frosted dialog card.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoAlertDialogSurface;

/// Full-screen modal barrier wrapper of a presented dialog.
///
/// Carries `ModalDialogBarrier` (barrier press/Escape raise
/// `RequestClose`) and parents the `ModalDialog` root. The barrier colour
/// paints on the root. Inline previews spawn no wrapper.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoAlertDialogBarrier {
    /// Owning dialog root.
    pub dialog: Entity,
    /// Whether a barrier tap (or Escape) may dismiss the dialog.
    pub dismissible: bool,
}

impl ModalBarrierMarker for CupertinoAlertDialogBarrier {
    fn modal_root(&self) -> Entity {
        self.dialog
    }

    fn barrier_dismissible(&self) -> bool {
        self.dismissible
    }
}

/// Entry/exit animation state of a spawned [`CupertinoAlertDialog`]:
/// Flutter's standard spring fades and scales 1.3 -> 1.0 forward, fades
/// only in reverse; the modal barrier fades with the same progress.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoAlertDialogState {
    /// Standard-spring entry progress in `0.0..=1.0` (drives fade/barrier).
    pub progress_spring: SpringScalar,
    /// Whether the dialog is presenting (scale applies) or dismissing.
    pub presenting: bool,
    /// Resolved barrier colour at its full alpha.
    pub barrier_color: Color,
    /// Dialog card surface entity whose scale/opacity are animated.
    pub surface: Entity,
    /// Whether the settled-dismissed event already fired for the
    /// current exit (reset by [`Self::dismiss`] / [`Self::present`]).
    pub dismissed_reported: bool,
    /// Whether the exit interaction shutdown (barrier non-pickable,
    /// modal tab group dropped) was already issued for this exit.
    pub exit_interaction_off: bool,
    /// Optional fixed-duration entry animation (CUP-07, Flutter's
    /// `insetAnimationDuration`): with `Some`, [`Self::advance`]
    /// eases progress to `1.0` over this duration along
    /// [`Self::animation_curve`] instead of following the standard
    /// spring. `None` (the default) keeps the spring.
    pub enter_duration: Option<Duration>,
    /// Optional fixed-duration exit animation (CUP-07): like
    /// [`Self::enter_duration`], for the reverse leg to `0.0`.
    pub exit_duration: Option<Duration>,
    /// Easing curve of the fixed-duration legs; ignored while both
    /// durations are `None` (the default spring timing).
    pub animation_curve: EasingCurve,
    /// Foundation `ScrollView` root wrapping the title/message
    /// content section (Flutter's `scrollController` target), or
    /// `None` when the dialog has no content. Hosts wrap it in a
    /// `bevy_ui_foundation::ScrollHandle` to drive the content
    /// scroll (CUP-07) — see the builder docs.
    pub content_scrollview: Option<Entity>,
    /// Foundation `ScrollView` root wrapping the actions section
    /// (Flutter's `actionScrollController` target), or `None` when
    /// the dialog has no actions.
    pub actions_scrollview: Option<Entity>,
    /// Progress the in-flight fixed-duration leg started from
    /// (bookkeeping for [`Self::advance_timed`]; reset by
    /// [`Self::dismiss`] / [`Self::present`]).
    timed_from: f32,
    /// Seconds accrued in the in-flight fixed-duration leg.
    timed_elapsed_secs: f32,
}

impl CupertinoAlertDialogState {
    /// Creates an entering state (progress 0, springing to presented).
    #[must_use]
    pub fn new(barrier_color: Color, surface: Entity) -> Self {
        let modal = ModalSpringState::entering(barrier_color);
        Self {
            progress_spring: modal.progress_spring,
            presenting: true,
            barrier_color: modal.barrier_color,
            surface,
            dismissed_reported: false,
            exit_interaction_off: false,
            enter_duration: None,
            exit_duration: None,
            animation_curve: EasingCurve::Linear,
            content_scrollview: None,
            actions_scrollview: None,
            timed_from: modal.progress_spring.value,
            timed_elapsed_secs: 0.0,
        }
    }

    /// Creates a settled presented state (no entry animation).
    #[must_use]
    pub fn settled(barrier_color: Color, surface: Entity) -> Self {
        let modal = ModalSpringState::settled(barrier_color);
        Self {
            progress_spring: modal.progress_spring,
            presenting: true,
            barrier_color: modal.barrier_color,
            surface,
            dismissed_reported: false,
            exit_interaction_off: false,
            enter_duration: None,
            exit_duration: None,
            animation_curve: EasingCurve::Linear,
            content_scrollview: None,
            actions_scrollview: None,
            timed_from: modal.progress_spring.value,
            timed_elapsed_secs: 0.0,
        }
    }

    /// The shared modal spring/barrier core these fields mirror.
    const fn modal(&self) -> ModalSpringState {
        ModalSpringState {
            progress_spring: self.progress_spring,
            barrier_color: self.barrier_color,
        }
    }

    /// Current entry progress in `0.0..=1.0`.
    #[must_use]
    pub const fn progress(&self) -> f32 {
        self.modal().progress()
    }

    /// Card scale: 1.3 -> 1.0 while presenting, pinned at 1.0 in reverse.
    #[must_use]
    pub fn scale(&self) -> f32 {
        if self.presenting {
            (1.0 - DIALOG_ENTRY_SCALE).mul_add(self.progress(), DIALOG_ENTRY_SCALE)
        } else {
            1.0
        }
    }

    /// Card opacity (the spring progress in both directions).
    #[must_use]
    pub const fn opacity(&self) -> f32 {
        self.progress()
    }

    /// Barrier colour at the current progress.
    #[must_use]
    pub fn barrier(&self) -> Color {
        self.modal().barrier()
    }

    /// Starts the fade-only reverse exit.
    ///
    /// Only starts the animation: the settled-dismissed event
    /// ([`CupertinoAlertDialogDismissed`]) fires from the step system
    /// once the spring settles at `0`, and picking/tabbing are
    /// disabled for the exit. The dialog is never auto-despawned.
    pub const fn dismiss(&mut self) {
        self.presenting = false;
        self.dismissed_reported = false;
        self.exit_interaction_off = false;
        let mut modal = self.modal();
        modal.dismiss();
        self.progress_spring = modal.progress_spring;
        self.timed_from = self.progress_spring.value;
        self.timed_elapsed_secs = 0.0;
    }

    /// Restarts the spring entry.
    pub const fn present(&mut self) {
        self.presenting = true;
        self.dismissed_reported = false;
        self.exit_interaction_off = false;
        let mut modal = self.modal();
        modal.present();
        self.progress_spring = modal.progress_spring;
        self.timed_from = self.progress_spring.value;
        self.timed_elapsed_secs = 0.0;
    }

    /// Whether the reverse exit has settled at `0` (the
    /// settled-dismissed event is due on the next step pass).
    #[must_use]
    pub fn is_settled_closed(&self) -> bool {
        !self.presenting && self.modal().is_settled_closed()
    }
}

impl ModalDismiss for CupertinoAlertDialogState {
    fn request_dismiss(&mut self) {
        self.dismiss();
    }
}

/// Emitted once when a presented alert dialog's reverse exit settles
/// at zero progress.
///
/// `RequestClose` (from a barrier tap or Escape) only *starts*
/// the fade-out.
///
/// During the exit, the barrier wrapper is non-pickable and the
/// modal tab group is dropped. This event fires from the step
/// system exactly when the spring settles.
///
/// The event is never swallowed on the way in: `RequestClose`
/// still propagates. The dialog is not auto-despawned.
///
/// A host that despawns on `RequestClose` skips the exit and this
/// event. A host that despawns here keeps the exit animation.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoAlertDialogDismissed {
    /// The dialog root entity.
    pub entity: Entity,
}

/// Role of a dialog text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoAlertDialogTextRole {
    /// Bold title at the top.
    Title,
    /// Message below the title.
    Content,
}

/// Marker on a dialog title or content text node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoAlertDialogText {
    /// Whether this is the title or the content.
    pub role: CupertinoAlertDialogTextRole,
}

/// Marker on the foundation `ScrollView` root wrapping the dialog
/// title/message column (Flutter puts the content section in a
/// `SingleChildScrollView`, `cupertino/dialog.dart:2040-2060`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoDialogContentScrollView;

/// Marker on the `ScrollView` root wrapping the dialog actions.
///
/// Flutter puts the actions in a `SingleChildScrollView` under a
/// `CupertinoScrollbar` (`cupertino/dialog.dart:2104-2110`), inside the
/// priority column at `cupertino/dialog.dart:405-423`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoDialogActionsScrollView;

/// Marker on the actions container of an alert dialog.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoDialogActions {
    /// Resolved action orientation.
    pub orientation: CupertinoDialogActionOrientation,
    /// Dialog card width the post-layout orientation measurement
    /// compares the laid-out action widths against.
    pub dialog_width_dp: f32,
    /// Whether the one-time post-layout orientation measurement has
    /// run (spawn fixes the orientation for every count except two).
    pub measured: bool,
    /// Action currently pressed by a sliding-tap drag, if any.
    pub sliding_pressed: Option<Entity>,
    /// Whether a title/content section sits above the actions
    /// (the flip correction needs it for corner radii).
    pub content_above: bool,
}

/// Marker on one dialog action.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoDialogActionButton {
    /// Whether the action is the default choice (semibold label).
    pub is_default_action: bool,
    /// Whether the action destroys data (red label).
    pub is_destructive_action: bool,
    /// Whether the action reacts to input.
    pub enabled: bool,
}

impl ModalActionMarker for CupertinoDialogActionButton {
    fn enabled(&self) -> bool {
        self.enabled
    }

    const PRESSED_COLOR: CupertinoDynamicColor = DIALOG_ACTION_PRESSED_COLOR;
}

/// Marker on a dialog action label.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoDialogActionLabel;

/// Marker on a hairline between dialog actions.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoDialogActionDivider {
    /// `true` for the vertical rule between horizontal actions.
    pub vertical: bool,
}

/// Emitted when a dialog or action-sheet action is activated.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoDialogActionActivated {
    /// The activated action entity.
    pub entity: Entity,
}

/// An `iOS`-style dialog action button.
///
/// Thin delegating wrapper over the shared `CupertinoModalAction`
/// spec (`super::shared`): the builder flags and getters forward to
/// the core, and the spawn forwards to `spawn_modal_action_button`
/// with the dialog geometry (plus the dialog label marker).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CupertinoDialogAction {
    inner: CupertinoModalAction,
}

impl CupertinoDialogAction {
    /// Creates an enabled, non-destructive action.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            inner: CupertinoModalAction::new(label),
        }
    }

    /// Marks the action as the default choice.
    #[must_use]
    pub const fn default_action(mut self, is_default_action: bool) -> Self {
        self.inner.is_default_action = is_default_action;
        self
    }

    /// Marks the action as destructive.
    #[must_use]
    pub const fn destructive(mut self, is_destructive_action: bool) -> Self {
        self.inner.is_destructive_action = is_destructive_action;
        self
    }

    /// Enables or disables the action.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.inner.enabled = enabled;
        self
    }

    /// The action label.
    #[must_use]
    pub fn label(&self) -> &str {
        self.inner.label()
    }

    /// Returns `true` for the default action.
    #[must_use]
    pub const fn is_default_action(&self) -> bool {
        self.inner.is_default_action()
    }

    /// Returns `true` for a destructive action.
    #[must_use]
    pub const fn is_destructive_action(&self) -> bool {
        self.inner.is_destructive_action()
    }

    /// Returns `true` when the action is enabled.
    #[must_use]
    pub const fn is_enabled(&self) -> bool {
        self.inner.is_enabled()
    }

    /// Spawns the action under `parent`.
    ///
    /// The flex basis stays `Val::Auto` so the action keeps its
    /// content size in either axis when a host lays it out on its
    /// own; the dialog's horizontal row overrides it with a zero
    /// basis (see `spawn_with_flex_basis`) so the two actions share
    /// the row equally instead of growing from their label widths.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_with_flex_basis(commands, parent, theme, Val::Auto, BorderRadius::ZERO)
    }

    /// Spawns the action with an explicit flex basis (the dialog
    /// row passes `Val::Px(0.0)` while horizontal and `Val::Auto`
    /// once stacked, where the basis would size the height).
    fn spawn_with_flex_basis(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        flex_basis: Val,
        border_radius: BorderRadius,
    ) -> Entity {
        // Dialog text never scales below 1.0 (`withClampedTextScaling`,
        // `cupertino/dialog.dart:438-441`) and the action padding scales
        // with the effective text scale (`padding = 8.0 * effectiveTextScale`).
        let clamped = dialog_clamped_theme(theme);
        let padding = clamped.scaled_font_size(8.0);
        let (button, label) =
            spawn_modal_action_button::<CupertinoDialogActionButton, CupertinoDialogActions>(
                commands,
                parent,
                &clamped,
                &self.inner,
                CupertinoDialogActionButton {
                    is_default_action: self.inner.is_default_action(),
                    is_destructive_action: self.inner.is_destructive_action(),
                    enabled: self.inner.is_enabled(),
                },
                Node {
                    border_radius,
                    flex_grow: 1.0,
                    flex_basis,
                    min_height: Val::Px(DIALOG_ACTION_MIN_HEIGHT_DP),
                    min_width: Val::Px(0.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(padding)),
                    ..Node::default()
                },
                dialog_action_style(),
                DIALOG_ACTION_FONT_SIZE,
            );
        commands.entity(label).insert(CupertinoDialogActionLabel);
        button
    }
}

// Press/release fills and the `RequestClose` dismiss live in
// `super::shared` (`on_modal_action_pointer_press` /
// `on_modal_action_pointer_release` / `on_modal_request_close`),
// instantiated for this widget's marker/state types at spawn.

/// Returns the action whose logical rect (`center`, `size`) contains
/// `position`, if any — the hit test behind Flutter's sliding tap
/// (`_SlidingTapGestureRecognizer`, `cupertino/dialog.dart:882-990`).
///
/// Thin delegate to the shared modal hit test
/// (`super::shared::modal_action_at_position`), which the action
/// sheet's sliding tap uses with the same rects; the rects themselves
/// come from the shared enabled-only rect builder, so disabled
/// actions are never returned.
#[must_use]
pub fn dialog_action_at_position(rects: &[(Entity, Vec2, Vec2)], position: Vec2) -> Option<Entity> {
    modal_action_at_position(rects, position)
}

impl ModalSlideContainer for CupertinoDialogActions {
    fn sliding_pressed(&self) -> Option<Entity> {
        self.sliding_pressed
    }

    fn set_sliding_pressed(&mut self, pressed: Option<Entity>) {
        self.sliding_pressed = pressed;
    }
}

/// An `iOS`-style alert dialog with a title, content, and actions.
///
/// Animation timing (CUP-07):
///
/// - By default, entry and exit follow the standard spring carried
///   by [`CupertinoAlertDialogState`].
/// - Setting [`Self::animation_duration`] (both legs), or
///   [`Self::enter_duration`] / [`Self::exit_duration`] for one
///   leg, switches that leg to a fixed-duration eased
///   interpolation along [`Self::animation_curve`].
///
/// Those Flutter settings are `insetAnimationDuration` and
/// `insetAnimationCurve` (`cupertino/dialog.dart:237-238,290-295`).
///
/// Scroll hooks (CUP-07):
///
/// - Flutter's `scrollController` and `actionScrollController`
///   have no controller object in Bevy.
/// - The spawned content and actions `ScrollView` roots are
///   recorded on the state as
///   [`CupertinoAlertDialogState::content_scrollview`] and
///   [`CupertinoAlertDialogState::actions_scrollview`].
/// - Those entities carry [`CupertinoDialogContentScrollView`]
///   and [`CupertinoDialogActionsScrollView`].
/// - Hosts drive them by wrapping the entity in a
///   `bevy_ui_foundation::ScrollHandle`.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoAlertDialog {
    title: Option<String>,
    content: Option<String>,
    actions: Vec<CupertinoDialogAction>,
    barrier_color: Option<Color>,
    barrier_dismissible: bool,
    inline_preview: bool,
    apply_safe_area: bool,
    keyboard_inset_dp: f32,
    enter_duration: Option<Duration>,
    exit_duration: Option<Duration>,
    animation_curve: EasingCurve,
}

impl CupertinoAlertDialog {
    /// Creates an empty alert dialog.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            title: None,
            content: None,
            actions: Vec::new(),
            barrier_color: None,
            // Flutter's `showCupertinoDialog` defaults to a
            // non-dismissible barrier (`barrierDismissible: false`,
            // `cupertino/route.dart:1414`); barrier dismissal is
            // opt-in via [`Self::barrier_dismissible`].
            barrier_dismissible: false,
            inline_preview: false,
            apply_safe_area: true,
            keyboard_inset_dp: 0.0,
            enter_duration: None,
            exit_duration: None,
            animation_curve: EasingCurve::Linear,
        }
    }

    /// Sets the bold title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the message below the title.
    #[must_use]
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Appends one action.
    #[must_use]
    pub fn action(mut self, action: CupertinoDialogAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Appends several actions.
    #[must_use]
    pub fn actions<I>(mut self, actions: I) -> Self
    where
        I: IntoIterator<Item = CupertinoDialogAction>,
    {
        self.actions.extend(actions);
        self
    }

    /// Overrides the modal barrier colour (default: Flutter's
    /// `kCupertinoModalBarrierColor` resolved from the theme brightness).
    #[must_use]
    pub const fn barrier_color(mut self, barrier_color: Color) -> Self {
        self.barrier_color = Some(barrier_color);
        self
    }

    /// Whether tapping outside the dialog (or pressing Escape)
    /// dismisses it. Default `false`, matching Flutter's
    /// `showCupertinoDialog` (`barrierDismissible: false`,
    /// `cupertino/route.dart:1414`); set `true` to opt into barrier
    /// dismissal. Inline previews have no barrier either way.
    #[must_use]
    pub const fn barrier_dismissible(mut self, barrier_dismissible: bool) -> Self {
        self.barrier_dismissible = barrier_dismissible;
        self
    }

    /// Returns `true` when a barrier tap dismisses the dialog.
    #[must_use]
    pub const fn is_barrier_dismissible(&self) -> bool {
        self.barrier_dismissible
    }

    /// Renders as a plain inline widget (no modal barrier, card spawns
    /// settled) for previews/showcase embeddings. An explicit
    /// [`Self::barrier_color`] still wins over the transparent barrier.
    #[must_use]
    pub const fn inline_preview(mut self, inline_preview: bool) -> Self {
        self.inline_preview = inline_preview;
        self
    }

    /// Returns `true` when the dialog renders as an inline preview (no
    /// barrier, settled entry state).
    #[must_use]
    pub const fn is_inline_preview(&self) -> bool {
        self.inline_preview
    }

    /// Keeps the dialog overlay clear of the bottom safe-area inset.
    ///
    /// The inset is the home indicator. The overlay's bottom padding
    /// is driven by the foundation safe-area insets.
    ///
    /// The bottom minimum is
    /// [`DIALOG_OVERLAY_VERTICAL_PADDING_DP`] plus any
    /// [`Self::keyboard_inset`]. It is never below Flutter's
    /// `_kDialogEdgePadding` floor of 20 dp
    /// (`cupertino/dialog.dart:94`).
    ///
    /// The default is `true`. Set `false` when the host already pads
    /// for the inset itself, so it is not applied twice.
    ///
    /// At a zero inset, the overlay padding is unchanged.
    ///
    /// This requires the foundation `sync_safe_area_system`. It is
    /// registered by `UiFoundationPlugin`, which `CupertinoPlugin`
    /// bundles.
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the bottom safe-area inset is applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.apply_safe_area
    }

    /// Adds a keyboard inset to the overlay's bottom padding.
    ///
    /// The value is in dp. It mirrors Flutter's
    /// `MediaQuery.viewInsets.bottom` term in the dialog's
    /// `AnimatedPadding` (`cupertino/dialog.dart:445-447`).
    ///
    /// Bevy exposes no window view-insets. The host supplies the
    /// current keyboard height instead: 0 when no keyboard is shown
    /// (the default).
    ///
    /// Negative and non-finite values clamp to 0 at spawn.
    ///
    /// The inset also raises the safe-area bottom minimum by the
    /// same amount. So the runtime safe-area sync
    /// (`max(inset, minimum)`) can never drop the padding below the
    /// keyboard.
    #[must_use]
    pub const fn keyboard_inset(mut self, keyboard_inset_dp: f32) -> Self {
        self.keyboard_inset_dp = keyboard_inset_dp;
        self
    }

    /// Returns the configured keyboard inset in dp (unsanitised; the
    /// spawn clamps it to `>= 0`).
    #[must_use]
    pub const fn keyboard_inset_dp(&self) -> f32 {
        self.keyboard_inset_dp
    }

    /// Resolves the action orientation from the configured actions.
    #[must_use]
    pub const fn action_orientation(&self) -> CupertinoDialogActionOrientation {
        dialog_action_orientation(self.actions.len())
    }
    /// Spawns the dialog under `parent` and returns the dialog card.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let keyboard_inset = non_negative_or(self.keyboard_inset_dp, 0.0);
        // Presented = `ModalDialog` under a `ModalDialogBarrier` wrapper
        // (barrier press/Escape raise `RequestClose` -> dismiss below);
        // the scaffold spawns wrapper + root + modal trap + observers.
        let (overlay, _barrier_wrapper) =
            spawn_modal_scaffold::<_, CupertinoAlertDialogBarrier, CupertinoAlertDialogState>(
                commands,
                parent,
                self.inline_preview,
                CupertinoAlertDialogRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    // Flutter's `AnimatedPadding` analogue: symmetric
                    // 40 dp horizontal (`cupertino/dialog.dart:447`)
                    // and 24 + 20 dp vertical — the `AnimatedPadding`
                    // term (`cupertino/dialog.dart:445-447`) folded
                    // together with the inner symmetric 20 dp
                    // `Padding` around the card
                    // (`cupertino/dialog.dart:458`) — plus the keyboard
                    // `viewInsets` on the bottom edge.
                    padding: UiRect::new(
                        Val::Px(DIALOG_EDGE_PADDING_DP * 2.0),
                        Val::Px(DIALOG_EDGE_PADDING_DP * 2.0),
                        Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP),
                        Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP + keyboard_inset),
                    ),
                    ..Node::default()
                },
                Some(Color::NONE),
                |root| CupertinoAlertDialogBarrier {
                    dialog: root,
                    dismissible: self.barrier_dismissible,
                },
            );
        // Flutter wraps the alert dialog in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/dialog.dart:434-435`):
        // stamp the overlay root so descendant runtime colour bindings
        // resolve their elevated quadrants. Spawn-time values authored
        // from `theme` below stay untouched.
        commands
            .entity(overlay)
            .insert(CupertinoInterfaceLevelScope::elevated());
        // Flutter announces the alert dialog itself with
        // `alertDialogLabel` (`cupertino/dialog.dart` Semantics);
        // the localization sync writes the label from the resource.
        commands
            .entity(overlay)
            .insert(CupertinoLocalizationLabel::alert_dialog());
        if self.apply_safe_area {
            // Bottom safe-area edge on the overlay, minimum at the
            // spawned bottom padding so a zero platform inset leaves
            // the layout unchanged and the keyboard inset is never
            // synced away. The sync is additive over the author basis
            // (`SafeAreaBase`), so the seeded basis carries a zero
            // bottom term and the vertical floor lives solely in the
            // minimum: written bottom = `max(platform inset, floor)`,
            // while the spawned node padding keeps the floor visible
            // before the first sync. The other edges keep the spawned
            // author padding as their basis.
            commands.entity(overlay).insert((
                SafeAreaNode::new().left(false).right(false).top(false),
                SafeAreaMinimum(SafeAreaInsets::new(
                    0.0,
                    0.0,
                    DIALOG_OVERLAY_VERTICAL_PADDING_DP + keyboard_inset,
                    0.0,
                )),
                SafeAreaBase::new(UiRect::new(
                    Val::Px(DIALOG_EDGE_PADDING_DP * 2.0),
                    Val::Px(DIALOG_EDGE_PADDING_DP * 2.0),
                    Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP),
                    Val::ZERO,
                )),
            ));
        }

        // WP-10 haptics anchor (pickers-owned wave): Flutter emits a
        // selection-click vibration when the dialog action sheet
        // presents (`_emitVibration`, `cupertino/dialog.dart:1642,2151`).
        // The host-haptics event lands with WP-10; this spawn is its
        // entry emit site — intentionally no event is defined here yet.

        // Dialog fonts clamp at a 1.0 minimum scale
        // (`withClampedTextScaling`, `cupertino/dialog.dart:438-441`);
        // every text/action spawn below goes through the clamped clone.
        let clamped_theme = dialog_clamped_theme(theme);
        let dialog_width = dialog_width_dp(theme);

        let solved_surface_color = solved_dialog_surface_color(theme, self.inline_preview);

        let surface = commands
            .spawn((
                CupertinoAlertDialogSurface,
                Node {
                    width: Val::Px(dialog_width),
                    max_width: Val::Percent(100.0),
                    max_height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    border_radius: BorderRadius::all(Val::Px(DIALOG_CLIP_RADIUS_DP)),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                CupertinoBgColor(solved_surface_color),
                BackgroundColor(theme.resolved_color(&solved_surface_color)),
                // Flutter's alert card is a `CupertinoPopupSurface`:
                // backdrop blur (30) composed with the brightness
                // saturation matrix, clipped to the 13 dp radius
                // above (`cupertino/dialog.dart:600-710`). Stock
                // `bevy_ui` cannot paint it — the spec is stamped
                // for a host backdrop pass (module docs in
                // `foundations::backdrop`).
                cupertino_popup_backdrop_filter(
                    theme.brightness,
                    super::popup::POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
                ),
                // Inline previews spawn settled; presented routes animate in.
                UiTransform::from_scale(Vec2::splat(if self.inline_preview {
                    1.0
                } else {
                    DIALOG_ENTRY_SCALE
                })),
                UiOpacity(if self.inline_preview { 1.0 } else { 0.0 }),
                ChildOf(overlay),
            ))
            .id();

        let barrier_color =
            resolve_modal_barrier_color(theme, self.barrier_color, self.inline_preview);
        let mut dialog_state = if self.inline_preview {
            CupertinoAlertDialogState::settled(barrier_color, surface)
        } else {
            CupertinoAlertDialogState::new(barrier_color, surface)
        };
        // CUP-07: the builder's fixed-duration timing lands on the
        // state (defaults: spring-timed, curve unused).
        dialog_state.enter_duration = self.enter_duration;
        dialog_state.exit_duration = self.exit_duration;
        dialog_state.animation_curve = self.animation_curve;
        // The state is inserted after the scroll sections spawn so
        // their roots can be recorded as the scroll hooks (CUP-07).
        let mut content_scrollview: Option<Entity> = None;
        let mut actions_scrollview: Option<Entity> = None;

        if self.title.is_some() || self.content.is_some() {
            // Flutter puts the title/message section in a
            // `SingleChildScrollView` (`_CupertinoAlertContentSection`,
            // `cupertino/dialog.dart:2040-2060`) so overlong content
            // scrolls instead of clipping; the foundation `ScrollView`
            // is the Bevy equivalent. The actions section keeps its
            // own (non-scrolling) layout, as in Flutter.
            let scroll_title = self.title.clone();
            let scroll_content = self.content.clone();
            let scroll_theme = clamped_theme.clone();
            let mut scroll_view = ScrollView::new(ScrollAxis::Vertical).show_scrollbar(true);
            scroll_view.style_mut().width = Val::Percent(100.0);
            scroll_view.style_mut().flex_shrink = 1.0;
            let element = AnyUiElement::from_fn(move |commands, parent| {
                let Some(parent) = parent else {
                    return Entity::PLACEHOLDER;
                };
                let column_theme = &scroll_theme;
                // Flutter pads the message 20 dp below
                // (`messagePadding` bottom `_kDialogEdgePadding` times
                // the text scale, `cupertino/dialog.dart:335`) and the
                // title 20 dp below when there is no message
                // (`cupertino/dialog.dart:329`), so the column bottom
                // is the full edge padding in every combination; the
                // 2 dp `row_gap` supplies the title-bottom 1 dp plus
                // message-top 1 dp between the two texts
                // (`cupertino/dialog.dart:326-337`).
                let content = commands
                    .spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::new(
                                Val::Px(DIALOG_EDGE_PADDING_DP),
                                Val::Px(DIALOG_EDGE_PADDING_DP),
                                Val::Px(DIALOG_EDGE_PADDING_DP),
                                Val::Px(DIALOG_EDGE_PADDING_DP),
                            ),
                            row_gap: Val::Px(DIALOG_TITLE_TO_CONTENT_SPACING_DP),
                            ..Node::default()
                        },
                        ChildOf(parent),
                    ))
                    .id();

                // Flutter centres dialog title and message text
                // (`_CupertinoAlertContentSection`, `cupertino/dialog.dart`:
                // `textAlign: TextAlign.center` for both).
                if let Some(title) = &scroll_title {
                    // WP-26-5/CUP-F01: the bespoke `_kCupertinoDialogTitleStyle`
                    // (`cupertino/dialog.dart:41-42`: 17 pt semibold, -0.5
                    // tracking, height 1.3) as a text style.
                    let style = dialog_title_style();
                    let _ = spawn_modal_text(
                        commands,
                        content,
                        title,
                        &style,
                        CupertinoColors::LABEL,
                        column_theme,
                        CupertinoAlertDialogText {
                            role: CupertinoAlertDialogTextRole::Title,
                        },
                    );
                }
                if let Some(message) = &scroll_content {
                    let style = dialog_content_style();
                    let _ = spawn_modal_text(
                        commands,
                        content,
                        message,
                        &style,
                        CupertinoColors::LABEL,
                        column_theme,
                        CupertinoAlertDialogText {
                            role: CupertinoAlertDialogTextRole::Content,
                        },
                    );
                }
                content
            });
            let scroll_root = scroll_view
                .child(element)
                .spawn_into(commands, Some(surface));
            commands
                .entity(scroll_root)
                .insert(CupertinoDialogContentScrollView);
            content_scrollview = Some(scroll_root);
        }

        if !self.actions.is_empty() {
            // Flutter scrolls the actions section too: the alert actions
            // layout sits in a `SingleChildScrollView` under a
            // `CupertinoScrollbar` (`cupertino/dialog.dart:2104-2110`) as
            // the priority column's bottom child
            // (`cupertino/dialog.dart:408-423`). The foundation vertical
            // `ScrollView` is the Bevy equivalent; its root keeps the
            // bottom's intrinsic height (`flex_shrink: 0`) while the
            // content scroller above absorbs height pressure, and the
            // step system derives the constraint-dependent bottom minimum
            // (`min(bottomMinHeight, bottomIntrinsic)`, or the
            // `maxHeight / 2` variant in accessibility mode) onto it.
            let orientation = self.action_orientation();
            let scroll_actions = self.actions.clone();
            let scroll_theme = clamped_theme;
            let divider_theme = theme.clone();
            let inline_preview = self.inline_preview;
            let has_content = self.title.is_some() || self.content.is_some();
            let rtl = theme.direction.is_rtl();
            let measured = scroll_actions.len() != 2;
            let mut scroll_view = ScrollView::new(ScrollAxis::Vertical).show_scrollbar(true);
            scroll_view.style_mut().width = Val::Percent(100.0);
            scroll_view.style_mut().flex_shrink = 0.0;
            let element = AnyUiElement::from_fn(move |commands, parent| {
                let Some(parent) = parent else {
                    return Entity::PLACEHOLDER;
                };
                let actions = commands
                    .spawn((
                        CupertinoDialogActions {
                            orientation,
                            content_above: has_content,
                            dialog_width_dp: dialog_width,
                            // Only the two-action case is provisional; the
                            // post-layout measurement decides it once
                            // (every other count is fixed at spawn).
                            measured,
                            sliding_pressed: None,
                        },
                        Node {
                            width: Val::Percent(100.0),
                            // No 67.8 dp node floor at spawn: Flutter's
                            // `_PriorityColumn` only guarantees
                            // `min(68.1, bottomIntrinsic)` under height
                            // pressure (`cupertino/dialog.dart:405-407,423,
                            // 2702-2710`); the step system derives that
                            // floor onto the scroll root once layout is
                            // known. The container itself keeps its
                            // intrinsic height (`flex_shrink: 0`).
                            flex_shrink: 0.0,
                            flex_direction: dialog_actions_flex_direction(orientation, rtl),
                            align_items: AlignItems::Stretch,
                            border: UiRect::top(Val::Px(DIALOG_DIVIDER_THICKNESS_DP)),
                            ..Node::default()
                        },
                        BorderColor::all(divider_theme.resolved_color(&CupertinoColors::SEPARATOR)),
                        CupertinoBorderColor(CupertinoColors::SEPARATOR),
                        // The top rule joins the hairline sync: its
                        // 0.3 dp border paints one physical pixel, so
                        // the sync paints its colour by the neighbour-edge model.
                        super::shared::CupertinoHairline {
                            inset_start_dp: 0.0,
                            full_width: true,
                            thickness_dp: DIALOG_DIVIDER_THICKNESS_DP,
                            physical_pixel: false,
                        },
                        super::dialog_fonts::dialog_divider_colors(&divider_theme, inline_preview),
                        ChildOf(parent),
                    ))
                    .id();
                observe_modal_slide_container::<CupertinoDialogActions, CupertinoDialogActionButton>(
                    commands, actions,
                );
                let last = scroll_actions.len().saturating_sub(1);
                // The zero basis only belongs to the horizontal
                // row, where equal `flex_grow` shares must start
                // from zero; stacked vertically the basis would
                // size each action's height and flatten tall
                // labels, so the stack keeps `Val::Auto`.
                let flex_basis = if orientation.is_horizontal() {
                    Val::Px(0.0)
                } else {
                    Val::Auto
                };
                for (index, action) in scroll_actions.iter().enumerate() {
                    // The pressed fill takes the card's clip radius
                    // at the corners it touches; interior corners
                    // stay square against neighbours/content.
                    let border_radius = modal_pressed_radius(
                        index,
                        last,
                        orientation.is_horizontal(),
                        rtl,
                        !has_content,
                        DIALOG_CLIP_RADIUS_DP,
                    );
                    let _ = action.spawn_with_flex_basis(
                        commands,
                        actions,
                        &scroll_theme,
                        flex_basis,
                        border_radius,
                    );
                    if index != last {
                        let _ = spawn_dialog_action_divider(
                            commands,
                            actions,
                            orientation.is_horizontal(),
                            inline_preview,
                            &divider_theme,
                        );
                    }
                }
                actions
            });
            let scroll_root = scroll_view
                .child(element)
                .spawn_into(commands, Some(surface));
            commands
                .entity(scroll_root)
                .insert(CupertinoDialogActionsScrollView);
            actions_scrollview = Some(scroll_root);
        }

        dialog_state.content_scrollview = content_scrollview;
        dialog_state.actions_scrollview = actions_scrollview;
        commands.entity(overlay).insert(dialog_state);

        surface
    }
}

impl Default for CupertinoAlertDialog {
    fn default() -> Self {
        Self::new()
    }
}
/// Derives each dialog actions scroller's minimum height.
///
/// The value is `min(bottomMinHeight, bottomIntrinsic)`. In
/// accessibility mode, the variant uses `maxHeight / 2` instead.
/// It is set once layout supplies both heights
/// (`cupertino/dialog.dart:405-423,2702-2710`).
///
/// The scroller's parent is the dialog surface card. Its
/// laid-out height stands in for Flutter's constraint maximum.
#[allow(
    clippy::too_many_arguments,
    reason = "the derivation reads the same container/scroller queries the spring step already touches"
)]
fn derive_dialog_actions_min_height(
    containers: &mut Query<(Entity, &mut CupertinoDialogActions, &mut Node, &Children)>,
    computed_nodes: &Query<&ComputedNode>,
    parents: &Query<&ChildOf>,
    scroller_markers: &Query<&CupertinoDialogActionsScrollView>,
    scroller_nodes: &mut Query<
        &mut Node,
        (
            With<CupertinoDialogActionsScrollView>,
            bevy::ecs::query::Without<CupertinoDialogActions>,
        ),
    >,
    accessibility: bool,
) {
    let mut min_height_updates: Vec<(Entity, f32)> = Vec::new();
    for (container, _marker, _node, _children) in &mut *containers {
        let Some(intrinsic_height) = computed_nodes
            .get(container)
            .ok()
            .and_then(logical_node_size)
            .map(|size| size.y)
        else {
            continue;
        };
        let mut scroller = None;
        let mut current = parents.get(container).ok().map(ChildOf::parent);
        while let Some(candidate) = current {
            if scroller_markers.get(candidate).is_ok() {
                scroller = Some(candidate);
                break;
            }
            current = parents.get(candidate).ok().map(ChildOf::parent);
        }
        let Some(scroller) = scroller else {
            continue;
        };
        let available_height = parents
            .get(scroller)
            .ok()
            .and_then(|parent| computed_nodes.get(parent.parent()).ok())
            .and_then(logical_node_size)
            .map(|size| size.y);
        let min_height =
            dialog_actions_min_height_dp(accessibility, available_height, intrinsic_height);
        if min_height > 0.0 {
            min_height_updates.push((scroller, min_height));
        }
    }
    for (scroller, min_height) in min_height_updates {
        if let Ok(mut node) = scroller_nodes.get_mut(scroller) {
            let expected = Val::Px(min_height);
            if node.min_height != expected {
                node.min_height = expected;
            }
        }
    }
}

/// Runs the one-time post-layout action-orientation measurement.
///
/// For a two-action dialog, each action's intrinsic width is
/// compared against its half-row slot.
///
/// That width is the label's `TextLayoutInfo` run width plus the
/// button's horizontal padding. Before any text layout exists,
/// the laid-out slot width is the fallback.
///
/// When either action overflows its slot, the provisional
/// horizontal row flips to a vertical stack, with the dividers
/// re-shaped to match. This is Flutter's `_useHorizontalLayout`
/// intrinsic-width rule (`cupertino/dialog.dart:2562-2585`).
///
/// The decision is taken once per dialog
/// (`CupertinoDialogActions::measured`). Until a layout pass
/// supplies both widths, the provisional spawn orientation
/// stands.
///
/// Finally it derives the actions scroller's constraint-dependent
/// minimum height ([`dialog_actions_min_height_dp`]) from the
/// laid-out actions and surface heights.
#[allow(
    clippy::too_many_arguments,
    reason = "the measurement reads the same container/action/divider queries the spring step already touches"
)]
pub fn step_cupertino_alert_dialogs_system(
    theme: Option<Res<CupertinoThemeData>>,
    mut containers: Query<(Entity, &mut CupertinoDialogActions, &mut Node, &Children)>,
    action_buttons: Query<&CupertinoDialogActionButton>,
    action_children: Query<&Children>,
    action_labels: Query<&CupertinoDialogActionLabel>,
    text_layouts: Query<&TextLayoutInfo>,
    computed_nodes: Query<&ComputedNode>,
    parents: Query<&ChildOf>,
    actions_scroller_markers: Query<&CupertinoDialogActionsScrollView>,
    mut actions_scroller_nodes: Query<
        &mut Node,
        (
            With<CupertinoDialogActionsScrollView>,
            bevy::ecs::query::Without<CupertinoDialogActions>,
        ),
    >,
    mut divider_markers: Query<&mut CupertinoDialogActionDivider>,
    mut divider_nodes: Query<
        &mut Node,
        (
            bevy::ecs::query::Without<CupertinoDialogActions>,
            bevy::ecs::query::Without<CupertinoDialogActionsScrollView>,
        ),
    >,
) {
    // Post-layout orientation measurement (once per two-action dialog).
    let mut flips: Vec<Entity> = Vec::new();
    for (container, mut marker, _node, children) in &mut containers {
        if marker.measured {
            continue;
        }
        let mut widths: Vec<f32> = Vec::new();
        let mut action_count = 0usize;
        let mut all_measured = true;
        for child in children {
            if action_buttons.get(*child).is_err() {
                continue;
            }
            action_count += 1;
            let intrinsic_width = dialog_action_intrinsic_width(
                *child,
                &action_children,
                &action_labels,
                &text_layouts,
                &computed_nodes,
                &divider_nodes,
            );
            if let Some(width) = intrinsic_width {
                widths.push(width);
            } else {
                all_measured = false;
                break;
            }
        }
        if !all_measured || action_count != 2 {
            continue;
        }
        marker.measured = true;
        // Flutter: horizontal only when every action's max intrinsic
        // width fits its half-row slot (`cupertino/dialog.dart:
        // 2562-2585`). Exactly two actions reach here, so exactly
        // one divider between them comes off the row width first.
        let half_row = (marker.dialog_width_dp - DIALOG_DIVIDER_THICKNESS_DP) / 2.0;
        if widths.iter().any(|width| *width > half_row) && marker.orientation.is_horizontal() {
            flips.push(container);
        }
    }
    for container in flips {
        let (divider_entities, action_entities): (Vec<Entity>, Vec<Entity>) =
            containers.get(container).map_or_else(
                |_| (Vec::new(), Vec::new()),
                |(_, _, _, children)| {
                    (
                        children
                            .iter()
                            .copied()
                            .filter(|child| divider_markers.get(*child).is_ok())
                            .collect(),
                        children
                            .iter()
                            .copied()
                            .filter(|child| action_buttons.get(*child).is_ok())
                            .collect(),
                    )
                },
            );
        if let Ok((_, mut marker, mut node, _)) = containers.get_mut(container) {
            marker.orientation = CupertinoDialogActionOrientation::Vertical;
            node.flex_direction = FlexDirection::Column;
        }
        // The zero basis sized the actions' widths in the row; in
        // the stack it would size their heights and flatten tall
        // labels, so restore the content-sized basis. The divider
        // query is the plain `&mut Node` fetch already in scope.
        // Corner radii follow the stack: the first action touches
        // the card top only when no content sits above it, the
        // last always touches the card bottom.
        let content_above = containers
            .get(container)
            .is_ok_and(|(_, marker, _, _)| marker.content_above);
        let last_index = action_entities.len().saturating_sub(1);
        for (index, action) in action_entities.iter().enumerate() {
            if let Ok(mut node) = divider_nodes.get_mut(*action) {
                node.flex_basis = Val::Auto;
                node.border_radius = modal_pressed_radius(
                    index,
                    last_index,
                    false,
                    false,
                    !content_above,
                    DIALOG_CLIP_RADIUS_DP,
                );
            }
        }
        for divider in divider_entities {
            set_dialog_divider_orientation(
                divider,
                false,
                &mut divider_markers,
                &mut divider_nodes,
            );
        }
    }

    // Direction sync: a horizontal actions row mirrors in RTL
    // (first action at the right, `cupertino/dialog.dart:2549-2570`);
    // a vertical stack keeps its order.
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    sync_dialog_actions_flex_direction(&mut containers, rtl);

    // Constraint-dependent actions-section floor on the scroll root:
    // `min(bottomMinHeight, bottomIntrinsic)` (or the accessibility
    // `maxHeight / 2` variant) once layout supplies both heights.
    let accessibility = theme.as_deref().is_some_and(dialog_is_accessibility_mode);
    derive_dialog_actions_min_height(
        &mut containers,
        &computed_nodes,
        &parents,
        &actions_scroller_markers,
        &mut actions_scroller_nodes,
        accessibility,
    );
}

/// Re-mirrors every horizontal actions row to the theme direction,
/// assigning only on a change so settled dialogs stay quiet.
fn sync_dialog_actions_flex_direction(
    containers: &mut Query<(Entity, &mut CupertinoDialogActions, &mut Node, &Children)>,
    rtl: bool,
) {
    for (_container, marker, mut node, _children) in containers.iter_mut() {
        let desired = dialog_actions_flex_direction(marker.orientation, rtl);
        if node.flex_direction != desired {
            node.flex_direction = desired;
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::super::modal_slide::pressed_corner_radius;
    use super::super::shared::{DIALOG_CONTENT_LETTER_SPACING_DP, DIALOG_TITLE_LETTER_SPACING_DP};
    use super::*;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::observer::On;
    use bevy::ecs::query::With;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::ResMut;
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
    use bevy::math::Vec2;
    use bevy::picking::Pickable;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{
        Pointer, PointerDrag as TestPointerDrag, PointerDragEnd as TestPointerDragEnd,
        PointerPress, PointerRelease,
    };
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{FontSize, LetterSpacing, LineHeight, TextFont};
    use bevy::ui::UiGlobalTransform;
    use bevy::ui_widgets::{Dialog, ModalDialog, ModalDialogBarrier, RequestClose};
    use bevy_a11y::AccessibilityNode;

    /// Records `CupertinoDialogActionActivated` emissions for assertions.
    #[derive(Resource, Default)]
    struct ActivatedLog(Vec<Entity>);

    fn record_activated(
        event: On<CupertinoDialogActionActivated>,
        mut log: Option<ResMut<ActivatedLog>>,
    ) {
        if let Some(log) = log.as_mut() {
            log.0.push(event.entity);
        }
    }

    /// Records `CupertinoAlertDialogDismissed` emissions for assertions.
    #[derive(Resource, Default)]
    struct DismissedLog(Vec<Entity>);

    fn record_dismissed(
        event: On<CupertinoAlertDialogDismissed>,
        mut log: Option<ResMut<DismissedLog>>,
    ) {
        if let Some(log) = log.as_mut() {
            log.0.push(event.entity);
        }
    }

    /// Spawns a dialog with the given theme; returns the surface entity.
    fn spawn_dialog_with_theme(app: &mut App, theme: &CupertinoThemeData) -> Entity {
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let surface = CupertinoAlertDialog::new()
            .title("Title")
            .content("Message")
            .action(CupertinoDialogAction::new("OK"))
            .action(CupertinoDialogAction::new("Cancel"))
            .inline_preview(true)
            .spawn(&mut commands, parent, theme);
        app.world_mut().flush();
        surface
    }

    fn entities_with<T: Component>(app: &mut App) -> Vec<Entity> {
        let mut query = app.world_mut().query_filtered::<Entity, With<T>>();
        query.iter(app.world()).collect()
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoContainmentPlugin);
        app
    }

    /// Settles a presented dialog's entry fade (WP-5/A-07: the bundled
    /// foundation opacity propagation dims descendants by the entry
    /// progress; also lets the propagation recapture press paints).
    fn settle_dialog(app: &mut App) {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(100),
        ));
        for _ in 0..25 {
            app.update();
        }
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
    }

    fn pointer_at(position: Vec2) -> Pointer {
        let target = NormalizedRenderTarget::None {
            width: 1280,
            height: 720,
        };
        Pointer::new(PointerId::Mouse, Location { target, position })
    }

    /// Spawns a one-action dialog; returns `(root, wrapper, action, parent)`.
    fn spawn_dialog(app: &mut App, inline: bool) -> (Entity, Option<Entity>, Entity, Entity) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let surface = CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("OK"))
            .inline_preview(inline)
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        let root = app
            .world()
            .get::<ChildOf>(surface)
            .map_or(parent, ChildOf::parent);
        let action = {
            let mut query = app
                .world_mut()
                .query::<(Entity, &CupertinoDialogActionButton)>();
            query
                .iter(app.world())
                .next()
                .map_or(Entity::PLACEHOLDER, |(e, _)| e)
        };
        let wrapper = app.world().get::<ChildOf>(root).map(ChildOf::parent);
        (root, wrapper, action, parent)
    }

    #[test]
    fn dialog_root_carries_elevated_interface_level_scope() {
        // Flutter wraps the alert dialog in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/dialog.dart:434-435`).
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        let roots = entities_with::<CupertinoAlertDialogRoot>(&mut app);
        assert_eq!(roots.len(), 1);
        assert_eq!(
            app.world().get::<CupertinoInterfaceLevelScope>(roots[0]),
            Some(&CupertinoInterfaceLevelScope::elevated())
        );
    }

    #[test]
    fn presented_dialog_carries_modal_dialog_role_trap_and_barrier() {
        let mut app = test_app();
        let (root, wrapper, action, _parent) = spawn_dialog(&mut app, false);
        app.world_mut().flush();
        // WP-5/A-07: action nodes publish via the foundation sync.
        app.update();
        let world = app.world();
        assert!(world.get::<ModalDialog>(root).is_some(), "ModalDialog root");
        assert!(world.get::<Dialog>(root).is_some(), "Dialog role component");
        let tab_group = world.get::<TabGroup>(root).unwrap();
        assert!(tab_group.modal, "modal tab trap");
        let node = &world.get::<AccessibilityNode>(root).unwrap().0;
        assert_eq!(node.role(), accesskit::Role::Dialog);
        let wrapper = wrapper.expect("barrier wrapper");
        assert_eq!(
            world
                .get::<CupertinoAlertDialogBarrier>(wrapper)
                .unwrap()
                .dialog,
            root
        );
        assert!(world.get::<ModalDialogBarrier>(wrapper).is_some());
        // Action button: tabbable + labelled.
        assert_eq!(world.get::<TabIndex>(action).unwrap().0, 0);
        let action_node = &world.get::<AccessibilityNode>(action).unwrap().0;
        assert_eq!(action_node.role(), accesskit::Role::Button);
        assert_eq!(action_node.label(), Some("OK"));
    }

    #[test]
    fn presented_dialog_announces_localized_alert_and_barrier_labels() {
        // WP-7: a dismissible barrier announces
        // `modalBarrierDismissLabel` and the dialog root announces
        // `alertDialogLabel`, both read from the resource at runtime
        // (Flutter `localizations.dart:483,550` defaults "Alert" /
        // "Dismiss").
        let mut app = test_app();
        app.insert_resource(
            crate::foundations::CupertinoLocalizations::default()
                .with_modal_barrier_dismiss_label("DismissIt")
                .with_alert_dialog_label("AlertIt"),
        );
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (root, wrapper) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let surface = CupertinoAlertDialog::new()
                .title("Title")
                .action(CupertinoDialogAction::new("OK"))
                .barrier_dismissible(true)
                .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            let root = app
                .world()
                .get::<ChildOf>(surface)
                .map_or(parent, ChildOf::parent);
            let wrapper = app
                .world()
                .get::<ChildOf>(root)
                .map(ChildOf::parent)
                .expect("barrier wrapper");
            (root, wrapper)
        };
        app.update();
        let world = app.world();
        assert_eq!(
            world
                .get::<bevy_ui_foundation::SemanticsProperties>(wrapper)
                .and_then(|props| props.label.as_deref()),
            Some("DismissIt"),
            "dismissible barrier announces the localized dismiss label"
        );
        assert_eq!(
            world
                .get::<bevy_ui_foundation::SemanticsProperties>(root)
                .and_then(|props| props.label.as_deref()),
            Some("AlertIt"),
            "dialog root announces the localized alert label"
        );
        assert_eq!(
            world.get::<AccessibilityNode>(root).unwrap().0.label(),
            Some("AlertIt"),
            "the Alert label reaches the published accessibility node"
        );

        // Non-dismissible (Flutter's `showCupertinoDialog` default):
        // the barrier announces nothing, the root keeps the default.
        let mut app = test_app();
        let (root, wrapper, _action, _parent) = spawn_dialog(&mut app, false);
        app.update();
        let world = app.world();
        let wrapper = wrapper.expect("barrier wrapper");
        assert!(
            world
                .get::<bevy_ui_foundation::SemanticsProperties>(wrapper)
                .is_none_or(|props| props.label.is_none()),
            "non-dismissible barrier carries no dismiss label"
        );
        assert_eq!(
            world
                .get::<bevy_ui_foundation::SemanticsProperties>(root)
                .and_then(|props| props.label.as_deref()),
            Some("Alert"),
            "default alert label is Flutter's \"Alert\""
        );
    }

    #[test]
    fn request_close_dismisses_presented_dialog_but_not_inline() {
        // Flutter's `showCupertinoDialog` default is non-dismissible
        // (`barrierDismissible: false`, `cupertino/route.dart:1414`):
        // a default dialog ignores the barrier `RequestClose`, while
        // the explicit opt-in starts the fade-out.
        let mut app = test_app();
        let (root, wrapper, _action, _parent) = spawn_dialog(&mut app, false);
        app.world_mut().flush();
        let wrapper = wrapper.expect("barrier wrapper");
        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        let state = app.world().get::<CupertinoAlertDialogState>(root).unwrap();
        assert!(
            state.presenting,
            "default dialog ignores barrier RequestClose (Flutter default)"
        );

        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (root, wrapper) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let surface = CupertinoAlertDialog::new()
                .title("Title")
                .action(CupertinoDialogAction::new("OK"))
                .barrier_dismissible(true)
                .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            let root = app
                .world()
                .get::<ChildOf>(surface)
                .map_or(parent, ChildOf::parent);
            let wrapper = app.world().get::<ChildOf>(root).map(ChildOf::parent);
            (root, wrapper.expect("barrier wrapper"))
        };
        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        let state = app.world().get::<CupertinoAlertDialogState>(root).unwrap();
        assert!(
            !state.presenting,
            "dismissible dialog fades out on barrier RequestClose"
        );

        let mut app = test_app();
        let (root, wrapper, _action, parent) = spawn_dialog(&mut app, true);
        let world = app.world();
        assert!(wrapper.is_none() || wrapper == Some(parent));
        assert!(world.get::<ModalDialog>(root).is_none());
        assert!(
            world
                .get::<CupertinoAlertDialogState>(root)
                .unwrap()
                .presenting
        );
    }

    #[test]
    fn dialog_dismissed_event_fires_only_when_the_exit_settles() {
        // Modal lifecycle contract: `RequestClose` starts the exit
        // (wrapper non-pickable, tab group dropped, no event yet);
        // `CupertinoAlertDialogDismissed` fires once the spring
        // settles at zero. On the old code the wrapper stayed
        // pickable with its tab trap for the whole exit.
        let mut app = test_app();
        app.world_mut().init_resource::<DismissedLog>();
        app.world_mut().add_observer(record_dismissed);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (root, wrapper) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let surface = CupertinoAlertDialog::new()
                .title("Title")
                .action(CupertinoDialogAction::new("OK"))
                .barrier_dismissible(true)
                .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            let root = app
                .world()
                .get::<ChildOf>(surface)
                .map_or(parent, ChildOf::parent);
            let wrapper = app.world().get::<ChildOf>(root).map(ChildOf::parent);
            (root, wrapper.expect("barrier wrapper"))
        };
        settle_dialog(&mut app);
        assert_eq!(app.world().resource::<DismissedLog>().0, [] as [Entity; 0],);

        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        let state = app.world().get::<CupertinoAlertDialogState>(root).unwrap();
        assert!(!state.presenting, "exit started");
        assert!(
            app.world().resource::<DismissedLog>().0.is_empty(),
            "no settled event while the exit animates"
        );
        assert_eq!(
            app.world().get::<Pickable>(wrapper),
            Some(&Pickable::IGNORE),
            "barrier wrapper is non-pickable during the exit"
        );
        assert!(
            app.world().get::<TabGroup>(root).is_none(),
            "modal tab group is dropped during the exit"
        );

        settle_dialog(&mut app);
        assert_eq!(
            app.world().resource::<DismissedLog>().0.as_slice(),
            [root],
            "settled event fires exactly once at zero progress"
        );
    }

    #[test]
    fn dialog_action_pressed_fill_paints_and_restores() {
        let mut app = test_app();
        let (_root, _wrapper, action, _parent) = spawn_dialog(&mut app, false);
        app.world_mut().flush();
        settle_dialog(&mut app);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: action,
            pointer: pointer_at(Vec2::new(10.0, 10.0)),
            button: PointerButton::Primary,
            hit: hit.clone(),
            count: 1,
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(action).unwrap().0,
            theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR)
        );
        app.world_mut().trigger(PointerRelease {
            entity: action,
            pointer: pointer_at(Vec2::new(10.0, 10.0)),
            button: PointerButton::Primary,
            hit,
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(action).unwrap().0,
            Color::NONE
        );
    }

    /// App with the foundation safe-area sync registered (the bundle
    /// `CupertinoPlugin` adds) and a 34 dp bottom inset (home
    /// indicator; Flutter `MediaQuery.viewPadding.bottom`,
    /// `cupertino/bottom_tab_bar.dart:148`).
    fn safe_area_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(bevy_ui_foundation::UiFoundationPlugin);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(super::super::CupertinoContainmentPlugin);
        app.insert_resource(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        app
    }

    /// Spawns a one-action dialog variant; returns `(overlay, surface)`.
    fn spawn_dialog_variant(
        app: &mut App,
        apply_safe_area: bool,
        keyboard_inset_dp: f32,
    ) -> (Entity, Entity) {
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands.spawn(Node::default()).id();
        let surface = CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("OK"))
            .apply_safe_area(apply_safe_area)
            .keyboard_inset(keyboard_inset_dp)
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        let overlay = app
            .world()
            .get::<ChildOf>(surface)
            .map_or(parent, ChildOf::parent);
        (overlay, surface)
    }

    #[test]
    fn dialog_overlay_bottom_follows_safe_area_and_keyboard_inset() {
        // Flutter pads the dialog overlay with `viewInsets` + 24 dp
        // vertical (`cupertino/dialog.dart:445-447`) plus a further
        // symmetric 20 dp around the card (`cupertino/dialog.dart:
        // 458`), for a 44 dp vertical floor: with a 34 dp bottom
        // inset the synced padding is `max(34, 44) = 44`; a 100 dp
        // keyboard inset raises the minimum to 144 dp and wins.
        let mut app = safe_area_test_app();
        let (overlay, _surface) = spawn_dialog_variant(&mut app, true, 0.0);
        app.update();
        let world = app.world();
        let node = world.get::<SafeAreaNode>(overlay).expect("bottom node");
        assert!(node.edges.bottom);
        assert!(!node.edges.top);
        let minimum = world.get::<SafeAreaMinimum>(overlay).expect("minimum");
        assert_eq!(
            minimum.0,
            SafeAreaInsets::new(0.0, 0.0, DIALOG_OVERLAY_VERTICAL_PADDING_DP, 0.0)
        );
        // The additive sync folds over the seeded author basis, whose
        // bottom term is zero so the floor above is not counted twice.
        let base = world.get::<SafeAreaBase>(overlay).expect("author basis");
        assert_eq!(base.padding.bottom, Val::ZERO);
        assert_eq!(
            base.padding.top,
            Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP)
        );
        let padding = world.get::<Node>(overlay).unwrap().padding;
        assert_eq!(padding.bottom, Val::Px(44.0));
        assert_eq!(padding.top, Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP));
        assert_eq!(padding.left, Val::Px(DIALOG_EDGE_PADDING_DP * 2.0));

        // Clearing the insets returns to the spawned 44 dp floor.
        app.world_mut()
            .resource_mut::<SafeAreaInsets>()
            .set(0.0, 0.0, 0.0, 0.0);
        app.update();
        assert_eq!(
            app.world().get::<Node>(overlay).unwrap().padding.bottom,
            Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP)
        );

        let mut app = safe_area_test_app();
        let (overlay, _surface) = spawn_dialog_variant(&mut app, true, 100.0);
        app.update();
        assert_eq!(
            app.world().get::<Node>(overlay).unwrap().padding.bottom,
            Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP + 100.0)
        );

        // WP-16/C58 alias rule: the builder's `keyboard_inset` stays
        // the dialog's keyboard term — driving the foundation
        // `ViewInsets` resource (300 dp, the scaffold keyboard) must
        // not overwrite it. The synced bottom stays at the
        // `44 + 100` floor because the safe-area minimum carries the
        // builder inset and the derived padding only shrinks.
        app.world_mut()
            .insert_resource(bevy_ui_foundation::ViewInsets::new(0.0, 0.0, 300.0, 0.0));
        app.update();
        assert_eq!(
            app.world().get::<Node>(overlay).unwrap().padding.bottom,
            Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP + 100.0),
            "ViewInsets must not overwrite the dialog keyboard inset alias"
        );
    }

    #[test]
    fn dialog_safe_area_opt_out_keeps_keyboard_padding_only() {
        let mut app = safe_area_test_app();
        let (overlay, _surface) = spawn_dialog_variant(&mut app, false, 100.0);
        app.update();
        let world = app.world();
        assert!(world.get::<SafeAreaNode>(overlay).is_none());
        assert!(world.get::<SafeAreaMinimum>(overlay).is_none());
        assert!(world.get::<SafeAreaBase>(overlay).is_none());
        assert_eq!(
            world.get::<Node>(overlay).unwrap().padding.bottom,
            Val::Px(DIALOG_OVERLAY_VERTICAL_PADDING_DP + 100.0),
            "keyboard inset still applies without the safe-area sync"
        );
    }

    #[test]
    fn dialog_width_switch_and_minimum_text_clamp_match_flutter() {
        // Flutter: 310 dp when the scaled 14 pt reference crosses
        // 14 * 1.4 (`cupertino/dialog.dart:186-193`); dialog text never
        // scales below 1.0 (`withClampedTextScaling`, `:438-441`).
        for (scale, expected_width, expected_title_px) in [
            (1.0, DIALOG_WIDTH_DP, 17.0),
            (1.5, DIALOG_ACCESSIBILITY_WIDTH_DP, 25.5),
            (0.7, DIALOG_WIDTH_DP, 17.0),
        ] {
            let mut app = test_app();
            let theme = CupertinoThemeData::default().with_text_scale(scale);
            assert_eq!(dialog_width_dp(&theme), expected_width, "scale {scale}");
            let surface = spawn_dialog_with_theme(&mut app, &theme);
            assert_eq!(
                app.world().get::<Node>(surface).unwrap().width,
                Val::Px(expected_width),
                "scale {scale}"
            );
            let mut query = app
                .world_mut()
                .query::<(&CupertinoAlertDialogText, &TextFont)>();
            let title_font = query
                .iter(app.world())
                .find(|(text, _)| text.role == CupertinoAlertDialogTextRole::Title)
                .map(|(_, font)| font.font_size);
            assert_eq!(
                title_font,
                Some(FontSize::Px(expected_title_px)),
                "scale {scale}: title clamps at >= 1.0"
            );
        }
    }

    #[test]
    #[allow(
        clippy::float_cmp_const,
        reason = "pins the exact Flutter tracking constants -0.5/-0.2"
    )]
    fn dialog_title_and_content_letter_spacing_match_flutter() {
        // Flutter: title tracking -0.5 (`_kCupertinoDialogTitleStyle`,
        // `cupertino/dialog.dart:42`), content tracking -0.2
        // (`_kCupertinoDialogContentStyle`, `cupertino/dialog.dart:52`).
        // Both styles are `inherit: false`, so no ambient tracking leaks in.
        assert_eq!(DIALOG_TITLE_LETTER_SPACING_DP, -0.5);
        assert_eq!(DIALOG_CONTENT_LETTER_SPACING_DP, -0.2);
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        app.world_mut().flush();
        let mut query = app
            .world_mut()
            .query::<(&CupertinoAlertDialogText, &LetterSpacing)>();
        let mut spacing = |role| {
            query
                .iter(app.world())
                .find(|(text, _)| text.role == role)
                .map(|(_, spacing)| *spacing)
        };
        assert_eq!(
            spacing(CupertinoAlertDialogTextRole::Title),
            Some(LetterSpacing::Px(DIALOG_TITLE_LETTER_SPACING_DP))
        );
        assert_eq!(
            spacing(CupertinoAlertDialogTextRole::Content),
            Some(LetterSpacing::Px(DIALOG_CONTENT_LETTER_SPACING_DP))
        );
    }

    #[test]
    fn dialog_clip_radius_scrollable_content_title_spacing_and_actions_intrinsic() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let surface = spawn_dialog_with_theme(&mut app, &theme);
        let world = app.world();
        // Effective clip radius 13 (`CupertinoPopupSurface`, dialog.dart:577).
        assert_eq!(
            world.get::<Node>(surface).unwrap().border_radius.top_left.x,
            Val::Px(DIALOG_CLIP_RADIUS_DP)
        );
        // CUP-20: the alert card is a `CupertinoPopupSurface`, so it
        // carries the 30 dp blur + light-saturation backdrop spec
        // (`cupertino/dialog.dart:600-710`) for a host backdrop pass.
        assert_eq!(
            world
                .get::<bevy_ui_foundation::UiBackdropFilter>(surface)
                .copied(),
            Some(cupertino_popup_backdrop_filter(
                theme.brightness,
                super::super::popup::POPUP_SURFACE_DEFAULT_BLUR_SIGMA,
            ))
        );
        // Content lives in a foundation ScrollView.
        let scrollers = entities_with::<CupertinoDialogContentScrollView>(&mut app);
        assert_eq!(scrollers.len(), 1);
        assert!(
            app.world()
                .get::<bevy_ui_foundation::ScrollViewState>(scrollers[0])
                .is_some()
        );
        // Title/message spacing is Flutter's 1 + 1 dp = 2 dp.
        let title_parent = {
            let mut query = app
                .world_mut()
                .query::<(&CupertinoAlertDialogText, &ChildOf)>();
            query
                .iter(app.world())
                .find(|(text, _)| text.role == CupertinoAlertDialogTextRole::Title)
                .map(|(_, parent)| parent.parent())
                .expect("title text")
        };
        assert_eq!(
            app.world().get::<Node>(title_parent).unwrap().row_gap,
            Val::Px(DIALOG_TITLE_TO_CONTENT_SPACING_DP)
        );
        // Content column bottom padding is the full 20 dp edge
        // padding (`messagePadding` bottom, `cupertino/dialog.dart:
        // 335`), not the 1 dp title/message separator inset.
        assert_eq!(
            app.world()
                .get::<Node>(title_parent)
                .unwrap()
                .padding
                .bottom,
            Val::Px(DIALOG_EDGE_PADDING_DP)
        );
        // Actions section carries no 67.8 dp node floor: Flutter's
        // `_PriorityColumn` gives the bottom its intrinsic height
        // (45 dp action + 0.3 dp divider = 45.3 dp for two horizontal
        // actions) and only guarantees `min(68.1, intrinsic)` under
        // height pressure (`cupertino/dialog.dart:405-407,2702-2710`),
        // so the node keeps its intrinsic height and cannot shrink.
        let mut query = app.world_mut().query::<(&CupertinoDialogActions, &Node)>();
        let (_, node) = query.iter(app.world()).next().expect("actions node");
        assert_eq!(node.min_height, Val::Auto);
        assert_eq!(node.flex_shrink, 0.0);
    }

    #[test]
    #[allow(
        clippy::float_cmp_const,
        reason = "pins the exact Flutter line-height multipliers 1.3/1.35"
    )]
    fn dialog_title_and_content_line_heights_match_flutter() {
        // Flutter: title height 1.3 (`_kCupertinoDialogTitleStyle`,
        // `cupertino/dialog.dart:41`), content height 1.35
        // (`_kCupertinoDialogContentStyle`, `cupertino/dialog.dart:
        // 51`). Neither style comes from the theme text theme (which
        // has no height field), so the multipliers ride on the modal
        // text spawn — dialog-only, unlike the action sheet's
        // height-less content style (`cupertino/dialog.dart:74-82`).
        assert_eq!(DIALOG_TITLE_LINE_HEIGHT_FACTOR, 1.3);
        assert_eq!(DIALOG_CONTENT_LINE_HEIGHT_FACTOR, 1.35);
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        app.world_mut().flush();
        let mut query = app
            .world_mut()
            .query::<(&CupertinoAlertDialogText, Option<&LineHeight>)>();
        let mut line_height = |role| {
            query
                .iter(app.world())
                .find(|(text, _)| text.role == role)
                .and_then(|(_, height)| height.copied())
        };
        assert_eq!(
            line_height(CupertinoAlertDialogTextRole::Title),
            Some(LineHeight::RelativeToFont(DIALOG_TITLE_LINE_HEIGHT_FACTOR))
        );
        assert_eq!(
            line_height(CupertinoAlertDialogTextRole::Content),
            Some(LineHeight::RelativeToFont(
                DIALOG_CONTENT_LINE_HEIGHT_FACTOR
            ))
        );
    }

    #[test]
    fn two_long_actions_flip_to_vertical_after_layout_measurement() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        assert_eq!(actions.len(), 2);
        for action in actions {
            app.world_mut().entity_mut(action).insert(ComputedNode {
                size: Vec2::new(200.0, 45.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            });
        }
        app.update();
        let mut query = app.world_mut().query::<(&CupertinoDialogActions, &Node)>();
        let (marker, node) = query.iter(app.world()).next().expect("actions node");
        assert_eq!(
            marker.orientation,
            CupertinoDialogActionOrientation::Vertical,
            "200 + 200 dp of actions overflow the 270 dp dialog"
        );
        assert!(marker.measured);
        assert_eq!(node.flex_direction, FlexDirection::Column);
        let divider = entities_with::<CupertinoDialogActionDivider>(&mut app)[0];
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        let world = app.world();
        assert!(
            !world
                .get::<CupertinoDialogActionDivider>(divider)
                .unwrap()
                .vertical
        );
        let divider_node = world.get::<Node>(divider).unwrap();
        assert_eq!(divider_node.width, Val::Percent(100.0));
        // The 0.3 dp rule is raised to one physical pixel by the
        // hairline sync (1.0 dp at this app's scale factor 1.0).
        assert_eq!(divider_node.height, Val::Px(1.0));
        // Corner radii follow the flip to the stack: the first
        // action is square (content above), the last takes the
        // card's bottom corners.
        let first_radius = world.get::<Node>(actions[0]).unwrap().border_radius;
        let last_radius = world.get::<Node>(actions[1]).unwrap().border_radius;
        assert_eq!(first_radius, BorderRadius::ZERO);
        assert_eq!(
            last_radius,
            pressed_corner_radius(0.0, 0.0, DIALOG_CLIP_RADIUS_DP, DIALOG_CLIP_RADIUS_DP)
        );
    }

    #[test]
    fn two_fitting_actions_stay_horizontal_after_measurement() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        for action in entities_with::<CupertinoDialogActionButton>(&mut app) {
            app.world_mut().entity_mut(action).insert(ComputedNode {
                size: Vec2::new(100.0, 45.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            });
        }
        app.update();
        let mut query = app.world_mut().query::<&CupertinoDialogActions>();
        let marker = query.iter(app.world()).next().expect("actions marker");
        assert_eq!(
            marker.orientation,
            CupertinoDialogActionOrientation::Horizontal
        );
        assert!(marker.measured);
    }

    #[test]
    fn two_dialog_actions_share_the_row_equally() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        assert_eq!(actions.len(), 2);
        for action in actions {
            assert_eq!(
                app.world().get::<Node>(action).unwrap().flex_basis,
                Val::Px(0.0),
                "equal flex-grow shares must start from a zero basis, \
                 not from each label's intrinsic width"
            );
        }
    }

    #[test]
    fn action_exceeding_its_half_row_stacks_even_when_the_sum_fits() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        assert_eq!(actions.len(), 2);
        for (index, action) in actions.into_iter().enumerate() {
            let width = if index == 0 { 200.0 } else { 50.0 };
            app.world_mut().entity_mut(action).insert(ComputedNode {
                size: Vec2::new(width, 45.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            });
        }
        app.update();
        let mut query = app.world_mut().query::<&CupertinoDialogActions>();
        let marker = query.iter(app.world()).next().expect("actions marker");
        assert_eq!(
            marker.orientation,
            CupertinoDialogActionOrientation::Vertical,
            "200 dp exceeds its half-row slot although 200 + 50 dp fits \
             the 270 dp dialog"
        );
        assert!(marker.measured);
        // The flip to vertical restores the content-sized basis:
        // a zero basis would size each action's height instead of
        // its width and flatten tall labels.
        for action in entities_with::<CupertinoDialogActionButton>(&mut app) {
            assert_eq!(
                app.world().get::<Node>(action).unwrap().flex_basis,
                Val::Auto,
                "stacked action {action:?}"
            );
        }
    }

    /// App with Bevy's real `UiPlugin` layout (plus the containment
    /// plugin), so `ComputedNode` sizes come from Taffy.
    fn real_layout_test_app() -> App {
        use bevy::asset::AssetApp as _;
        use bevy::image::{Image, TextureAtlasLayout};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::input::InputPlugin,
            bevy::picking::PickingPlugin,
            bevy::picking::InteractionPlugin,
            bevy::text::TextPlugin,
            bevy::ui::UiPlugin,
            bevy_ui_foundation::UiFoundationPlugin,
            crate::foundations::CupertinoFoundationsPlugin,
            super::super::CupertinoContainmentPlugin,
        ));
        app.init_asset::<Image>();
        app.init_asset::<TextureAtlasLayout>();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::ZERO,
        ));
        app.update();
        app
    }

    /// Loads the workspace Roboto fixture onto every dialog action
    /// label so text shapes at real metrics, then settles layout.
    fn shape_action_labels(app: &mut App) {
        let font = app
            .world_mut()
            .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
            .add(bevy::text::Font::from_bytes(
                include_bytes!("../../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
            ));
        for label in entities_with::<CupertinoDialogActionLabel>(app) {
            app.world_mut()
                .get_mut::<TextFont>(label)
                .expect("label font")
                .font = bevy::text::FontSource::Handle(font.clone());
        }
        for _ in 0..6 {
            app.update();
        }
    }

    /// `(label, computed size)` per dialog action, by label text.
    fn action_sizes(app: &mut App) -> Vec<(String, Vec2)> {
        let actions = entities_with::<CupertinoDialogActionButton>(app);
        actions
            .into_iter()
            .map(|action| {
                let label = app
                    .world()
                    .get::<Children>(action)
                    .expect("action children")
                    .iter()
                    .find_map(|child| {
                        app.world()
                            .get::<bevy::ui::widget::Text>(*child)
                            .map(|text| text.0.clone())
                    })
                    .expect("action label text");
                let size = app
                    .world()
                    .get::<ComputedNode>(action)
                    .expect("action computed node")
                    .size;
                (label, size)
            })
            .collect()
    }

    #[test]
    fn horizontal_pair_gets_equal_widths_for_labels_of_different_length() {
        let mut app = real_layout_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(600.0),
                ..Node::default()
            })
            .id();
        let _surface = CupertinoAlertDialog::new()
            .title("Allow notifications?")
            .action(CupertinoDialogAction::new("Delete"))
            .action(CupertinoDialogAction::new("No"))
            .inline_preview(true)
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        shape_action_labels(&mut app);
        let sizes = action_sizes(&mut app);
        assert_eq!(sizes.len(), 2, "sizes: {sizes:?}");
        assert!(
            (sizes[0].1.x - sizes[1].1.x).abs() <= 1.0,
            "both actions share the row equally regardless of label \
             length, got {sizes:?}"
        );
        assert!(
            sizes.iter().all(|(_, size)| size.x > 100.0),
            "each action takes about half of the 270 dp dialog, got {sizes:?}"
        );
    }

    #[test]
    fn stacked_actions_with_a_tall_label_keep_their_full_height() {
        let mut app = real_layout_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let mut commands = app.world_mut().commands();
        let parent = commands
            .spawn(Node {
                width: Val::Px(400.0),
                height: Val::Px(600.0),
                ..Node::default()
            })
            .id();
        let _surface = CupertinoAlertDialog::new()
            .title("Title")
            .action(CupertinoDialogAction::new("Short"))
            .action(CupertinoDialogAction::new(
                "Line one\nLine two\nLine three\nLine four",
            ))
            .action(CupertinoDialogAction::new("Other"))
            .inline_preview(true)
            .spawn(&mut commands, parent, &theme);
        app.world_mut().flush();
        shape_action_labels(&mut app);
        let sizes = action_sizes(&mut app);
        assert_eq!(sizes.len(), 3, "sizes: {sizes:?}");
        let tall = sizes
            .iter()
            .find(|(label, _)| label.contains("Line one"))
            .expect("tall action");
        assert!(
            tall.1.y > DIALOG_ACTION_MIN_HEIGHT_DP + 10.0,
            "the four-line label keeps its full height above the \
             45 dp minimum, got {tall:?} (all: {sizes:?})"
        );
        for action in entities_with::<CupertinoDialogActionButton>(&mut app) {
            assert_eq!(
                app.world().get::<Node>(action).unwrap().flex_basis,
                Val::Auto,
                "stacked action {action:?} must not carry the horizontal zero basis"
            );
        }
    }

    #[test]
    fn barrier_dismissible_false_ignores_barrier_request_close() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (root, wrapper) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let surface = CupertinoAlertDialog::new()
                .title("Title")
                .action(CupertinoDialogAction::new("OK"))
                .barrier_dismissible(false)
                .spawn(&mut commands, parent, &theme);
            app.world_mut().flush();
            let root = app
                .world()
                .get::<ChildOf>(surface)
                .map_or(parent, ChildOf::parent);
            let wrapper = app.world().get::<ChildOf>(root).map(ChildOf::parent);
            (root, wrapper.expect("barrier wrapper"))
        };
        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        assert!(
            app.world()
                .get::<CupertinoAlertDialogState>(root)
                .unwrap()
                .presenting,
            "non-dismissible barrier keeps the dialog presented"
        );
    }

    #[test]
    fn pressed_dialog_action_hides_its_dividers_until_release() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        settle_dialog(&mut app);
        let divider = entities_with::<CupertinoDialogActionDivider>(&mut app)[0];
        let action = entities_with::<CupertinoDialogActionButton>(&mut app)[0];
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: action,
            pointer: pointer_at(Vec2::new(10.0, 10.0)),
            button: PointerButton::Primary,
            hit: hit.clone(),
            count: 1,
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(divider).unwrap().0,
            theme.resolved_color(&DIALOG_SURFACE_COLOR),
            "divider adjacent to the pressed action hides into the surface"
        );
        app.world_mut().trigger(PointerRelease {
            entity: action,
            pointer: pointer_at(Vec2::new(10.0, 10.0)),
            button: PointerButton::Primary,
            hit,
        });
        app.update();
        // Released, the divider returns to its coverage-adjusted
        // idle colour (0.3 dp rule raised to one physical pixel).
        assert_eq!(
            app.world().get::<BackgroundColor>(divider).unwrap().0,
            crate::components::containment::shared::divider_paint_color(
                &theme,
                &crate::components::containment::dialog_fonts::dialog_divider_colors(&theme, true),
                DIALOG_DIVIDER_THICKNESS_DP,
                1.0,
            )
        );
    }

    #[test]
    fn sliding_tap_over_second_action_activates_it_on_release() {
        let mut app = test_app();
        app.world_mut().init_resource::<ActivatedLog>();
        app.world_mut().add_observer(record_activated);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        settle_dialog(&mut app);
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        assert_eq!(actions.len(), 2);
        // First action spans x 10..110, second 110..210 (logical).
        let centers = [60.0, 160.0];
        for (action, center_x) in actions.iter().zip(centers) {
            app.world_mut().entity_mut(*action).insert((
                ComputedNode {
                    size: Vec2::new(100.0, 20.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_xy(center_x, 10.0),
            ));
        }
        let container = entities_with::<CupertinoDialogActions>(&mut app)[0];
        let second = actions[1];
        app.world_mut().trigger(TestPointerDrag {
            entity: container,
            pointer: pointer_at(Vec2::new(160.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(160.0, 10.0),
            delta: Vec2::new(160.0, 10.0),
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(second).unwrap().0,
            theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR),
            "sliding onto the second action presses it"
        );
        app.world_mut().trigger(TestPointerDragEnd {
            entity: container,
            pointer: pointer_at(Vec2::new(160.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(160.0, 10.0),
        });
        app.update();
        let log = &app.world().resource::<ActivatedLog>().0;
        // Exactly one semantic activation: the sliding release emits
        // `Activate` only, and the containment observer translates it
        // once — no direct-plus-translated double trigger.
        assert_eq!(
            log.as_slice(),
            [second],
            "drag release activates the slid-onto action exactly once: {log:?}"
        );
        assert_eq!(
            app.world().get::<BackgroundColor>(second).unwrap().0,
            Color::NONE,
            "fill restores after the sliding release"
        );
    }

    #[test]
    fn sliding_tap_never_paints_or_activates_a_disabled_action() {
        // Flutter routes sliding taps only to enabled buttons
        // (`cupertino/dialog.dart:2267-2279`): a disabled action is
        // excluded from the hit rects, paints nothing, and confirms
        // nothing — neither `Activate` nor a translated
        // `CupertinoDialogActionActivated`.
        let mut app = test_app();
        app.world_mut().init_resource::<ActivatedLog>();
        app.world_mut().add_observer(record_activated);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoAlertDialog::new()
                .title("Title")
                .action(CupertinoDialogAction::new("OK"))
                .action(CupertinoDialogAction::new("Delete").enabled(false))
                .inline_preview(true)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let actions = entities_with::<CupertinoDialogActionButton>(&mut app);
        assert_eq!(actions.len(), 2);
        let (enabled, disabled) = (actions[0], actions[1]);
        for (action, center_x) in actions.iter().zip([60.0, 160.0]) {
            app.world_mut().entity_mut(*action).insert((
                ComputedNode {
                    size: Vec2::new(100.0, 20.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_xy(center_x, 10.0),
            ));
        }
        let container = entities_with::<CupertinoDialogActions>(&mut app)[0];
        // Slide onto the disabled action: no pressed paint.
        app.world_mut().trigger(TestPointerDrag {
            entity: container,
            pointer: pointer_at(Vec2::new(160.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(160.0, 10.0),
            delta: Vec2::new(160.0, 10.0),
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(disabled).unwrap().0,
            Color::NONE,
            "a disabled action is never slide-painted"
        );
        // Releasing over it activates nothing.
        app.world_mut().trigger(TestPointerDragEnd {
            entity: container,
            pointer: pointer_at(Vec2::new(160.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(160.0, 10.0),
        });
        app.update();
        assert!(
            app.world().resource::<ActivatedLog>().0.is_empty(),
            "releasing over a disabled action emits no activation"
        );
        // The enabled action still slides and confirms exactly once.
        app.world_mut().trigger(TestPointerDrag {
            entity: container,
            pointer: pointer_at(Vec2::new(60.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(60.0, 10.0),
            delta: Vec2::new(60.0, 10.0),
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(enabled).unwrap().0,
            theme.resolved_color(&DIALOG_ACTION_PRESSED_COLOR),
            "sliding onto the enabled action presses it"
        );
        app.world_mut().trigger(TestPointerDragEnd {
            entity: container,
            pointer: pointer_at(Vec2::new(60.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(60.0, 10.0),
        });
        app.update();
        assert_eq!(
            app.world().resource::<ActivatedLog>().0.as_slice(),
            [enabled],
            "the enabled slide confirms exactly once"
        );
    }

    #[test]
    fn dialog_barrier_dismissible_defaults_to_flutters_false() {
        // `showCupertinoDialog(barrierDismissible: false)`,
        // `cupertino/route.dart:1414`.
        assert!(!CupertinoAlertDialog::new().is_barrier_dismissible());
        let mut app = test_app();
        let (_root, wrapper, _action, _parent) = spawn_dialog(&mut app, false);
        let wrapper = wrapper.expect("barrier wrapper");
        assert!(
            !app.world()
                .get::<CupertinoAlertDialogBarrier>(wrapper)
                .unwrap()
                .dismissible,
            "the spawned barrier marker carries the Flutter default"
        );
    }

    #[test]
    fn dialog_actions_min_height_matches_priority_column_floors() {
        // Flutter `_PriorityColumn` (`cupertino/dialog.dart:405-423,
        // 2702-2710`): effective floor `min(bottomMinHeight,
        // bottomIntrinsic)`; bottom minimum 67.8 + 0.3 divider, or
        // `maxHeight / 2` + divider in accessibility mode.
        let approx = |actual: f32, expected: f32| (actual - expected).abs() < 1e-4;
        assert!(
            approx(dialog_actions_min_height_dp(false, Some(400.0), 45.0), 45.0),
            "short actions keep their intrinsic height"
        );
        assert!(
            approx(
                dialog_actions_min_height_dp(false, Some(400.0), 100.0),
                DIALOG_ACTIONS_SECTION_MIN_HEIGHT_DP + DIALOG_DIVIDER_THICKNESS_DP
            ),
            "tall actions floor at 67.8 + 0.3"
        );
        assert!(
            approx(
                dialog_actions_min_height_dp(true, Some(100.0), 100.0),
                50.0 + DIALOG_DIVIDER_THICKNESS_DP
            ),
            "accessibility mode floors at maxHeight / 2 + divider"
        );
        assert!(
            approx(dialog_actions_min_height_dp(true, None, 100.0), 100.0),
            "without an available height the intrinsic height stands"
        );
    }

    #[test]
    fn dialog_actions_and_content_scrollers_show_scrollbars() {
        // Flutter wraps both sections in a `CupertinoScrollbar` +
        // `SingleChildScrollView` (`cupertino/dialog.dart:2040-2060,
        // 2104-2110`); the foundation `ScrollView::show_scrollbar(true)`
        // overlay tracks are the Bevy-visible sign.
        use bevy_ui_foundation::ScrollViewScrollbarTrack;

        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let _surface = spawn_dialog_with_theme(&mut app, &theme);
        app.update();
        let actions_scrollers = entities_with::<CupertinoDialogActionsScrollView>(&mut app);
        assert_eq!(actions_scrollers.len(), 1);
        assert!(
            app.world()
                .get::<bevy_ui_foundation::ScrollViewState>(actions_scrollers[0])
                .is_some()
        );
        let tracks = entities_with::<ScrollViewScrollbarTrack>(&mut app);
        assert_eq!(
            tracks.len(),
            2,
            "content and actions scrollers each spawn a scrollbar track"
        );
    }

    #[test]
    fn two_actions_flip_by_label_intrinsic_width_not_slot_width() {
        // Flutter `_useHorizontalLayout` compares each action's max
        // intrinsic width (its label at full font size) against the
        // half-row slot (`cupertino/dialog.dart:2562-2585`), not the
        // flex-grown slot widths Bevy lays out. Labels measuring 200 dp
        // of run geometry flip the row even though both laid-out slots
        // are a fitting 100 dp; labels at 100 dp stay horizontal.
        use bevy::math::Rect;
        use bevy::text::{RunGeometry, TextLayoutInfo};

        for (label_width, stays_horizontal) in [(200.0, false), (100.0, true)] {
            let mut app = test_app();
            let theme = app.world().resource::<CupertinoThemeData>().clone();
            let _surface = spawn_dialog_with_theme(&mut app, &theme);
            // Fitting laid-out slots (the old, wrong signal).
            for action in entities_with::<CupertinoDialogActionButton>(&mut app) {
                app.world_mut().entity_mut(action).insert(ComputedNode {
                    size: Vec2::new(100.0, 45.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                });
            }
            let run = RunGeometry {
                bounds: Rect::new(0.0, 0.0, label_width, 20.0),
                ..RunGeometry::default()
            };
            for label in entities_with::<CupertinoDialogActionLabel>(&mut app) {
                app.world_mut().entity_mut(label).insert(TextLayoutInfo {
                    run_geometry: vec![run.clone()],
                    ..TextLayoutInfo::default()
                });
            }
            app.update();
            let mut query = app.world_mut().query::<&CupertinoDialogActions>();
            let marker = query.iter(app.world()).next().expect("actions marker");
            assert!(marker.measured);
            assert_eq!(
                marker.orientation,
                if stays_horizontal {
                    CupertinoDialogActionOrientation::Horizontal
                } else {
                    CupertinoDialogActionOrientation::Vertical
                },
                "label run width {label_width} decides the flip"
            );
        }
    }
}

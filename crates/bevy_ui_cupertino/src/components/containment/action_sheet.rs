//! Action-sheet presentation: constants, builder, spawn, and systems.
//!
//! This module models Flutter's `CupertinoActionSheet` with a
//! separated Cancel card. It owns the sheet's geometry helpers,
//! entry/exit state, and the systems that step the slide animation
//! and sync safe-area geometry.
//!
//! Fixed-duration inset-animation timing lives in the
//! `action_sheet_timing` submodule.

use super::action_sheet_fonts::{
    ACTION_SHEET_BUTTON_VERTICAL_PADDING_BASE_DP, ACTION_SHEET_BUTTON_VERTICAL_PADDING_FACTOR,
    action_sheet_action_style, action_sheet_actions_min_height_dp,
    action_sheet_button_font_size_for_theme, action_sheet_content_style, solved_sheet_colors,
};
use super::modal_slide::{
    ModalActionDividerColors, ModalActionMarker, ModalSlideContainer, modal_pressed_radius,
    observe_modal_slide_container,
};
use super::shared::{
    CupertinoModalAction, ModalBarrierMarker, ModalDismiss, ModalSpringState, logical_node_size,
    modal_dimmed_scaffold, resolve_modal_barrier_color, spawn_hairline_sized,
    spawn_modal_action_button, spawn_modal_scaffold, spawn_modal_text, step_timing,
};
use crate::foundations::backdrop::CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP;
use crate::foundations::colors::{CupertinoDynamicColor, CupertinoInterfaceLevelScope};
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::{With, Without};
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, JustifyContent, Node, Overflow,
    PositionType, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::ModalDialogBarrier;
use bevy::window::{PrimaryWindow, Window};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::{
    AnyUiElement, EasingCurve, IntoUiElement, MediaQueryData, ParentElement, SafeAreaBase,
    SafeAreaInsets, SafeAreaMinimum, SafeAreaNode, ScrollAxis, ScrollView, SpringScalar, Styled,
    TickerGate, UiMotionConfig,
};

use std::time::Duration;

/// Fixed-duration inset-animation timing (CUP-07), split out for
/// the file-size limit; inherent impls on the action-sheet types.
#[path = "action_sheet_timing.rs"]
mod action_sheet_timing;

// ---------------------------------------------------------------------------
// Action sheets
// ---------------------------------------------------------------------------

/// Corner radius of the main action-sheet card
/// (`BorderRadius.all(Radius.circular(12.0))` on the main sheet clip,
/// `cupertino/dialog.dart:1324-1328`).
pub const ACTION_SHEET_CORNER_RADIUS_DP: f32 = 12.0;

/// Corner radius of the separated Cancel card
/// (`_kCornerRadius` 14.0, `cupertino/dialog.dart:85,1688`).
pub const ACTION_SHEET_CANCEL_CORNER_RADIUS_DP: f32 = 14.0;

/// Thickness of the hairlines between action-sheet buttons and below
/// the content section (`_kDividerThickness`, 0.3 dp).
pub const ACTION_SHEET_DIVIDER_THICKNESS_DP: f32 = 0.3;

/// Minimum height reserved for the actions section of the main card.
///
/// Flutter's `_kActionSheetActionsSectionMinHeight` (84 dp) plus the
/// divider thickness is the priority column's bottom minimum
/// (`cupertino/dialog.dart:1950`).
///
/// The priority column only guarantees
/// `min(bottomMinHeight, bottomIntrinsic)` under height pressure
/// (`cupertino/dialog.dart:2702-2710`), so the effective floor is
/// [`action_sheet_actions_min_height_dp`], derived onto the actions
/// scroller by the step system once layout is known.
pub const ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP: f32 = 84.0;

/// Gap between the screen edge and the action sheet.
pub const ACTION_SHEET_EDGE_PADDING_DP: f32 = 8.0;

/// Minimum top padding of a portrait action sheet
/// (`_kDialogEdgePadding`, `cupertino/dialog.dart:94`): the
/// portrait `_topPadding` never drops below it
/// (`cupertino/dialog.dart:1285-1288`).
pub const ACTION_SHEET_DIALOG_EDGE_PADDING_DP: f32 = 20.0;

/// Top padding of a full-height action sheet in dp.
///
/// Flutter `_CupertinoActionSheetState._topPadding`
/// (`cupertino/dialog.dart:1250-1288`): landscape always stops
/// [`ACTION_SHEET_EDGE_PADDING_DP`] below the top; portrait stops
/// at the top view padding scaled by Flutter's clamped ratio
/// curve (1.0 at ≤47 dp, `54/59` at ≥59 dp, linearly between),
/// rounded and floored at [`ACTION_SHEET_DIALOG_EDGE_PADDING_DP`].
///
/// Non-finite or negative view paddings read as 0.
#[must_use]
pub fn action_sheet_top_padding_dp(landscape: bool, view_padding_top_dp: f32) -> f32 {
    if landscape {
        return ACTION_SHEET_EDGE_PADDING_DP;
    }
    let view_padding = positive_or(view_padding_top_dp, 0.0);
    let ratio = if view_padding <= 47.0 {
        1.0
    } else if view_padding >= 59.0 {
        54.0 / 59.0
    } else {
        // Flutter `_lerp` (`cupertino/dialog.dart:1236-1244`).
        1.0 + (54.0 / 59.0 - 1.0) * (view_padding - 47.0) / 12.0
    };
    (ratio * view_padding)
        .round()
        .max(ACTION_SHEET_DIALOG_EDGE_PADDING_DP)
}

/// Short-side extent of the screen in dp for `size`.
///
/// Flutter `actionSheetWidth` (`cupertino/dialog.dart:1331-1334`):
/// the width in portrait, the height in landscape (square is
/// portrait, like the foundation orientation). Non-finite or
/// non-positive axes read as 0.
#[must_use]
pub fn action_sheet_short_side_width_dp(size: Vec2) -> f32 {
    let width = positive_or(size.x, 0.0);
    let height = positive_or(size.y, 0.0);
    if width > height { height } else { width }
}

/// Gap between the main sheet and the separated Cancel card.
pub const ACTION_SHEET_CANCEL_GAP_DP: f32 = 8.0;

/// Horizontal padding of the action sheet content block.
pub const ACTION_SHEET_CONTENT_HORIZONTAL_PADDING_DP: f32 = 16.0;

/// Vertical padding of the action sheet content block.
pub const ACTION_SHEET_CONTENT_VERTICAL_PADDING_DP: f32 = 13.5;

/// Minimum height of one action-sheet button.
pub const ACTION_SHEET_BUTTON_MIN_HEIGHT_DP: f32 = 57.17;

/// Horizontal padding of an action-sheet button.
pub const ACTION_SHEET_BUTTON_HORIZONTAL_PADDING_DP: f32 = 10.0;

/// Font size of action-sheet title and message.
pub const ACTION_SHEET_CONTENT_FONT_SIZE: f32 = 13.0;

/// Translucent fill of the main action-sheet card.
pub const ACTION_SHEET_BACKGROUND_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0xFC, 0xFC, 0xFC, 0xC8),
    Color::srgba_u8(0x29, 0x29, 0x29, 0xBE),
);

/// Fill of the separated Cancel card.
pub const ACTION_SHEET_CANCEL_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgb_u8(0xFF, 0xFF, 0xFF),
    Color::srgb_u8(0x2C, 0x2C, 0x2C),
);

/// Colour of the action-sheet title and message.
pub const ACTION_SHEET_CONTENT_TEXT_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0x1D, 0x1D, 0x1D, 0x85),
    Color::srgba_u8(0xF1, 0xF1, 0xF1, 0x96),
);

/// Pressed fill of a main-card action-sheet action
/// (`_kActionSheetPressedColor`: `0xCAE0E0E0` light, `0xC1515151`
/// dark, `cupertino/dialog.dart:134-137`).
pub const ACTION_SHEET_ACTION_PRESSED_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgba_u8(0xE0, 0xE0, 0xE0, 0xCA),
        Color::srgba_u8(0x51, 0x51, 0x51, 0xC1),
    );

/// Pressed fill of the separated Cancel action
/// (`_kActionSheetCancelPressedColor`: `0xFFECECEC` light,
/// `0xFF494949` dark, `cupertino/dialog.dart:143-147`).
pub const ACTION_SHEET_CANCEL_PRESSED_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_dark(
        Color::srgb_u8(0xEC, 0xEC, 0xEC),
        Color::srgb_u8(0x49, 0x49, 0x49),
    );

/// Hairline colour between action-sheet buttons.
pub const ACTION_SHEET_DIVIDER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0xC9, 0xC9, 0xC9, 0xD4),
    Color::srgba_u8(0x7D, 0x7D, 0x7D, 0xD5),
);

/// Role of an action-sheet text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoActionSheetTextRole {
    /// Title above the message.
    Title,
    /// Explanatory message.
    Message,
}

/// Marker on an action-sheet title or message.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetText {
    /// Whether this is the title or the message.
    pub role: CupertinoActionSheetTextRole,
}

/// Marker on an action-sheet action label.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetActionLabel;

/// Marker on the full-screen action-sheet overlay.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetRoot;

/// Marker on the bottom-aligned action-sheet column.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetLayout;

/// Marker on the main action-sheet card.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetGroup;

/// Marker on the separated Cancel card.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetCancel {
    /// Action currently pressed by a sliding-tap drag, if any (the
    /// shared slide observers in `super::shared` drive this, exactly
    /// like the alert dialog's actions container).
    pub sliding_pressed: Option<Entity>,
}

impl ModalSlideContainer for CupertinoActionSheetCancel {
    fn sliding_pressed(&self) -> Option<Entity> {
        self.sliding_pressed
    }

    fn set_sliding_pressed(&mut self, pressed: Option<Entity>) {
        self.sliding_pressed = pressed;
    }
}

/// Marker on the gap between the main card and the Cancel card.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetCancelGap;

/// Marker on the foundation `ScrollView` root wrapping the main
/// card's actions column (Flutter scrolls the actions section in a
/// `SingleChildScrollView`, `cupertino/dialog.dart:1860-1875`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetActionsScrollView;

/// Marker on the `ScrollView` root wrapping the title/message content.
///
/// Flutter shares the alert dialog's scrollbar-wrapped content section
/// with the action sheet (`cupertino/dialog.dart:2040-2060`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetContentScrollView;

/// Marker on the column of actions inside
/// [`CupertinoActionSheetActionsScrollView`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetActions {
    /// Action currently pressed by a sliding-tap drag, if any.
    pub sliding_pressed: Option<Entity>,
}

impl ModalSlideContainer for CupertinoActionSheetActions {
    fn sliding_pressed(&self) -> Option<Entity> {
        self.sliding_pressed
    }

    fn set_sliding_pressed(&mut self, pressed: Option<Entity>) {
        self.sliding_pressed = pressed;
    }
}

/// Marker on the modal barrier painted behind an action sheet.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetBarrier {
    /// Owning action-sheet root.
    pub sheet: Entity,
    /// Whether a barrier tap (or Escape) may dismiss the sheet.
    pub dismissible: bool,
}

impl ModalBarrierMarker for CupertinoActionSheetBarrier {
    fn modal_root(&self) -> Entity {
        self.sheet
    }

    fn barrier_dismissible(&self) -> bool {
        self.dismissible
    }
}

/// Entry/exit animation state of a spawned [`CupertinoActionSheet`].
///
/// Flutter's `CupertinoModalPopupRoute` slides the sheet up from
/// `Offset(0, 1)` under the standard spring (stiffness 522.35, damping
/// 45.71) with the modal barrier fading in alongside.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoActionSheetState {
    /// Standard-spring entry progress in `0.0..=1.0`.
    pub progress_spring: SpringScalar,
    /// Resolved barrier colour at its full alpha.
    pub barrier_color: Color,
    /// Barrier entity whose background alpha is animated.
    pub barrier: Entity,
    /// Bottom-aligned layout entity translated by the slide.
    pub layout: Entity,
    /// Whether the settled-dismissed event already fired for the
    /// current exit (reset by [`Self::dismiss`] / [`Self::present`]).
    pub dismissed_reported: bool,
    /// Whether the exit interaction shutdown (barrier non-pickable,
    /// modal tab group dropped) was already issued for this exit.
    pub exit_interaction_off: bool,
    /// Whether the sheet geometry follows the safe-area insets
    /// and screen orientation (`CupertinoActionSheet::apply_safe_area`
    /// at spawn; the geometry sync skips the sheet entirely when
    /// `false`, leaving host-authored padding/width untouched).
    pub apply_safe_area: bool,
    /// Optional fixed-duration entry animation (CUP-07): with
    /// `Some`, [`Self::advance`] eases progress to `1.0` over this
    /// duration along [`Self::animation_curve`] instead of following
    /// the standard spring. `None` (the default) keeps the spring.
    pub enter_duration: Option<Duration>,
    /// Optional fixed-duration exit animation (CUP-07): like
    /// [`Self::enter_duration`], for the reverse leg to `0.0`.
    pub exit_duration: Option<Duration>,
    /// Easing curve of the fixed-duration legs; ignored while both
    /// durations are `None` (the default spring timing).
    pub animation_curve: EasingCurve,
    /// Foundation `ScrollView` root wrapping the title/message
    /// content section (Flutter's `messageScrollController` target),
    /// or `None` when the sheet has no title/message.
    ///
    /// Hosts wrap it in a `bevy_ui_foundation::ScrollHandle` to drive
    /// the content scroll (CUP-07) — see the builder docs.
    pub content_scrollview: Option<Entity>,
    /// Foundation `ScrollView` root wrapping the actions column
    /// (Flutter's `actionScrollController` target), or `None` when
    /// the sheet has no actions.
    pub actions_scrollview: Option<Entity>,
    /// Progress the in-flight fixed-duration leg started from
    /// (bookkeeping for [`Self::advance_timed`]; reset by
    /// [`Self::dismiss`] / [`Self::present`]).
    timed_from: f32,
    /// Seconds accrued in the in-flight fixed-duration leg.
    timed_elapsed_secs: f32,
}

impl CupertinoActionSheetState {
    /// Creates an entering state (progress 0, sliding up).
    #[must_use]
    pub fn new(barrier_color: Color, barrier: Entity, layout: Entity) -> Self {
        let modal = ModalSpringState::entering(barrier_color);
        Self {
            progress_spring: modal.progress_spring,
            barrier_color: modal.barrier_color,
            barrier,
            layout,
            dismissed_reported: false,
            exit_interaction_off: false,
            apply_safe_area: true,
            enter_duration: None,
            exit_duration: None,
            animation_curve: EasingCurve::Linear,
            content_scrollview: None,
            actions_scrollview: None,
            timed_from: modal.progress_spring.value,
            timed_elapsed_secs: 0.0,
        }
    }

    /// Creates a settled presented state.
    #[must_use]
    pub fn settled(barrier_color: Color, barrier: Entity, layout: Entity) -> Self {
        let modal = ModalSpringState::settled(barrier_color);
        Self {
            progress_spring: modal.progress_spring,
            barrier_color: modal.barrier_color,
            barrier,
            layout,
            dismissed_reported: false,
            exit_interaction_off: false,
            apply_safe_area: true,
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
}

impl ModalDismiss for CupertinoActionSheetState {
    fn request_dismiss(&mut self) {
        self.dismiss();
    }
}

/// Emitted once when a presented action sheet's reverse slide settles
/// at zero progress.
///
/// Contract: `RequestClose` (barrier tap / Escape) only *starts* the
/// slide-down — during the exit the barrier is non-pickable and the
/// modal tab group is dropped, and this event fires from the step
/// system exactly when the exit settles at zero progress.
///
/// The event is never swallowed on the way in (`RequestClose` still
/// propagates), and the sheet is not auto-despawned.
///
/// A host that despawns on `RequestClose` skips the exit and this
/// event; a host that despawns here keeps the exit animation.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoActionSheetDismissed {
    /// The action-sheet root entity.
    pub entity: Entity,
}

/// Marker on one action-sheet action.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity marker; the four flags track independent action properties (default/destructive/enabled/cancel)"
)]
pub struct CupertinoActionSheetActionButton {
    /// Whether the action is the default choice (semibold label).
    ///
    /// Stored on the marker for parity with the dialog action marker
    /// (the shared action spec carries it for both widgets); the
    /// semibold label itself is painted from the spec at spawn.
    pub is_default_action: bool,
    /// Whether the action destroys data (red label).
    pub is_destructive_action: bool,
    /// Whether the action reacts to input.
    pub enabled: bool,
    /// Whether this is the Cancel action.
    pub is_cancel: bool,
    /// Pressed fill for this action: the opaque cancel colour for
    /// the Cancel card, or the translucent main-card pressed fill
    /// solved onto the painted sheet surface (Flutter replaces the
    /// row background over the bare dimmed backdrop; see
    /// `solved_pressed_over_surface`).
    pub pressed_color: CupertinoDynamicColor,
}

impl ModalActionMarker for CupertinoActionSheetActionButton {
    fn enabled(&self) -> bool {
        self.enabled
    }

    const PRESSED_COLOR: CupertinoDynamicColor = ACTION_SHEET_ACTION_PRESSED_COLOR;

    fn pressed_color(&self) -> CupertinoDynamicColor {
        self.pressed_color
    }
}

/// An `iOS`-style action-sheet button.
///
/// Thin delegating wrapper over the shared `CupertinoModalAction`
/// spec (`super::shared`): the builder flags and getters forward to
/// the core, and the spawn forwards to `spawn_modal_action_button`
/// with the action-sheet geometry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CupertinoActionSheetAction {
    /// Shared modal-action spec this wrapper delegates to.
    inner: CupertinoModalAction,
}

impl CupertinoActionSheetAction {
    /// Creates an enabled, non-destructive action.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            inner: CupertinoModalAction::new(label),
        }
    }

    /// Marks the action as the default choice (semibold label).
    #[must_use]
    pub const fn default_action(mut self, is_default_action: bool) -> Self {
        self.inner.is_default_action = is_default_action;
        self
    }

    /// Marks the action as destructive (red label).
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
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_with_role(commands, parent, theme, false, false, BorderRadius::ZERO)
    }

    fn spawn_with_role(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        is_cancel: bool,
        inline_preview: bool,
        border_radius: BorderRadius,
    ) -> Entity {
        // Flutter derives both the button font size and its vertical
        // padding from the *scaled* font size: `_buttonFontSize`
        // (`cupertino/dialog.dart:1542-1559`) and `1.8 + fontSize * 0.4`
        // (`cupertino/dialog.dart:1583-1585`, 10.2 dp at scale 1), so
        // larger accessibility text grows the button instead of
        // squeezing its label. The shared spawn scales the font size
        // it is handed, so hand it the unscaled value (Flutter divides
        // by the scale factor before the `Text` for the same reason).
        let scaled_font_size = action_sheet_button_font_size_for_theme(theme);
        let vertical_padding = scaled_font_size.mul_add(
            ACTION_SHEET_BUTTON_VERTICAL_PADDING_FACTOR,
            ACTION_SHEET_BUTTON_VERTICAL_PADDING_BASE_DP,
        );
        let font_size = scaled_font_size / theme.effective_text_scale();
        let node = || Node {
            border_radius,
            width: Val::Percent(100.0),
            min_height: Val::Px(ACTION_SHEET_BUTTON_MIN_HEIGHT_DP),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            padding: UiRect::new(
                Val::Px(ACTION_SHEET_BUTTON_HORIZONTAL_PADDING_DP),
                Val::Px(ACTION_SHEET_BUTTON_HORIZONTAL_PADDING_DP),
                Val::Px(vertical_padding),
                Val::Px(vertical_padding),
            ),
            ..Node::default()
        };
        let marker = CupertinoActionSheetActionButton {
            is_default_action: self.inner.is_default_action(),
            is_destructive_action: self.inner.is_destructive_action(),
            enabled: self.inner.is_enabled(),
            is_cancel,
            pressed_color: if is_cancel {
                ACTION_SHEET_CANCEL_PRESSED_COLOR
            } else {
                super::action_sheet_fonts::solved_sheet_pressed_color(theme, inline_preview)
            },
        };
        let (button, label) = if is_cancel {
            spawn_modal_action_button::<CupertinoActionSheetActionButton, CupertinoActionSheetCancel>(
                commands,
                parent,
                theme,
                &self.inner,
                marker,
                node(),
                action_sheet_action_style(),
                font_size,
            )
        } else {
            spawn_modal_action_button::<CupertinoActionSheetActionButton, CupertinoActionSheetActions>(
                commands,
                parent,
                theme,
                &self.inner,
                marker,
                node(),
                action_sheet_action_style(),
                font_size,
            )
        };
        commands
            .entity(label)
            .insert(CupertinoActionSheetActionLabel);
        button
    }
}

// Press/release fills and the `RequestClose` dismiss live in
// `super::shared` (`on_modal_action_pointer_press` /
// `on_modal_action_pointer_release` / `on_modal_request_close`),
// instantiated for this widget's marker/state types at spawn.

/// An `iOS`-style bottom action sheet with a separated Cancel card.
///
/// Animation timing (CUP-07): by default the entry/exit follows the
/// standard spring carried by [`CupertinoActionSheetState`].
///
/// Setting [`Self::animation_duration`] (both legs) or
/// [`Self::enter_duration`] / [`Self::exit_duration`] switches that
/// leg to a fixed-duration eased interpolation along
/// [`Self::animation_curve`] (the Bevy analogue of Flutter's dialog
/// `insetAnimationDuration` / `insetAnimationCurve`,
/// `cupertino/dialog.dart:237-238,290-295`).
///
/// Scroll hooks (CUP-07): Flutter's `messageScrollController` /
/// `actionScrollController` have no controller object in Bevy.
///
/// The spawned content/actions `ScrollView` roots are recorded on
/// the state ([`CupertinoActionSheetState::content_scrollview`] /
/// [`CupertinoActionSheetState::actions_scrollview`], the entities
/// carrying [`CupertinoActionSheetContentScrollView`] /
/// [`CupertinoActionSheetActionsScrollView`]) and hosts drive them
/// by wrapping the entity in a `bevy_ui_foundation::ScrollHandle`.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoActionSheet {
    /// Optional title text shown above the message.
    title: Option<String>,
    /// Optional explanatory message shown below the title.
    message: Option<String>,
    /// Main-card actions, in spawn order.
    actions: Vec<CupertinoActionSheetAction>,
    /// Optional separated Cancel action.
    cancel: Option<CupertinoActionSheetAction>,
    /// Optional barrier colour overriding the theme-resolved default.
    barrier_color: Option<Color>,
    /// Whether a barrier tap or Escape may dismiss the sheet.
    barrier_dismissible: bool,
    /// Whether to render inline without a modal barrier or entry slide.
    inline_preview: bool,
    /// Whether safe-area insets constrain the sheet geometry.
    apply_safe_area: bool,
    /// Optional fixed-duration entry animation (CUP-07).
    enter_duration: Option<Duration>,
    /// Optional fixed-duration exit animation (CUP-07).
    exit_duration: Option<Duration>,
    /// Easing curve for the fixed-duration legs.
    animation_curve: EasingCurve,
}

impl CupertinoActionSheet {
    /// Creates an empty action sheet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            title: None,
            message: None,
            actions: Vec::new(),
            cancel: None,
            barrier_color: None,
            // Flutter's modal-popup route defaults to dismissible
            // (`cupertino/route.dart:1319`); kept as the default here.
            barrier_dismissible: true,
            inline_preview: false,
            apply_safe_area: true,
            enter_duration: None,
            exit_duration: None,
            animation_curve: EasingCurve::Linear,
        }
    }

    /// Sets the title.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the message below the title.
    #[must_use]
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Appends one action.
    #[must_use]
    pub fn action(mut self, action: CupertinoActionSheetAction) -> Self {
        self.actions.push(action);
        self
    }

    /// Appends several actions.
    #[must_use]
    pub fn actions<I>(mut self, actions: I) -> Self
    where
        I: IntoIterator<Item = CupertinoActionSheetAction>,
    {
        self.actions.extend(actions);
        self
    }

    /// Sets the separated Cancel action.
    #[must_use]
    pub fn cancel(mut self, cancel: CupertinoActionSheetAction) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// Overrides the modal barrier colour (default: Flutter's modal barrier
    /// colour resolved from the theme brightness).
    #[must_use]
    pub const fn barrier_color(mut self, barrier_color: Color) -> Self {
        self.barrier_color = Some(barrier_color);
        self
    }

    /// Whether tapping outside the sheet (or pressing Escape)
    /// dismisses it. Default `true`, matching Flutter's modal-popup
    /// route (`cupertino/route.dart:1319`).
    #[must_use]
    pub const fn barrier_dismissible(mut self, barrier_dismissible: bool) -> Self {
        self.barrier_dismissible = barrier_dismissible;
        self
    }

    /// Returns `true` when a barrier tap dismisses the sheet.
    #[must_use]
    pub const fn is_barrier_dismissible(&self) -> bool {
        self.barrier_dismissible
    }

    /// Renders the sheet as a plain inline widget instead of a presented
    /// route: no modal barrier is painted and the layout spawns settled
    /// (no slide-up entry spring).
    ///
    /// Flutter's `CupertinoActionSheet` as a plain widget paints no barrier
    /// (`cupertino/dialog.dart`); the barrier belongs to
    /// `CupertinoModalPopupRoute` (`cupertino/route.dart`).
    ///
    /// Use this for inline previews and showcase embeddings. An
    /// explicit [`Self::barrier_color`] still wins over the inline
    /// transparent barrier.
    #[must_use]
    pub const fn inline_preview(mut self, inline_preview: bool) -> Self {
        self.inline_preview = inline_preview;
        self
    }

    /// Returns `true` when the sheet renders as an inline preview (no
    /// barrier, settled entry state).
    #[must_use]
    pub const fn is_inline_preview(&self) -> bool {
        self.inline_preview
    }

    /// Keeps the sheet clear of the safe-area insets.
    ///
    /// This mirrors Flutter's `SafeArea` around the action sheet
    /// (`cupertino/dialog.dart:1336-1337`):
    ///
    /// - The top stop is `_topPadding`
    ///   ([`action_sheet_top_padding_dp`]: 8 dp in landscape, the
    ///   ratio-curved view padding floored at 20 dp in portrait —
    ///   CUP-02).
    /// - The sheet width caps at the short screen side in landscape
    ///   ([`action_sheet_short_side_width_dp`]).
    /// - The bottom inset pads the sheet layout with an 8 dp minimum
    ///   (`_kActionSheetEdgePadding`, `dialog.dart:102`).
    ///
    /// Default `true`; set `false` when the host already pads for
    /// the insets itself, so they are not applied twice.
    ///
    /// The bottom inset is driven by the foundation
    /// `sync_safe_area_system`; top stop and width are derived per
    /// frame by `sync_cupertino_action_sheet_geometry_system` from
    /// the foundation `MediaQueryData` (mirrored insets) and the
    /// primary window, so rotations land live.
    #[must_use]
    pub const fn apply_safe_area(mut self, apply: bool) -> Self {
        self.apply_safe_area = apply;
        self
    }

    /// Returns `true` when the safe-area insets are applied.
    #[must_use]
    pub const fn applies_safe_area(&self) -> bool {
        self.apply_safe_area
    }

    /// Returns `true` when content or actions fill the main card.
    #[must_use]
    pub const fn has_main_card(&self) -> bool {
        self.title.is_some() || self.message.is_some() || !self.actions.is_empty()
    }

    /// Spawns the action sheet under `parent` and returns the overlay root.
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
        // Presented sheet = `ModalDialog` under a `ModalDialogBarrier`
        // wrapper painting the barrier colour; root is pick-transparent so
        // outside presses reach the barrier. Inline keeps the old wiring:
        // its own barrier entity under the root (spawned below).
        let (root, wrapper) =
            spawn_modal_scaffold::<_, CupertinoActionSheetBarrier, CupertinoActionSheetState>(
                commands,
                parent,
                self.inline_preview,
                CupertinoActionSheetRoot,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    // An action sheet is bottom-aligned: stack the layout in a
                    // column and push it to the bottom edge.
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                None,
                |root| CupertinoActionSheetBarrier {
                    sheet: root,
                    dismissible: self.barrier_dismissible,
                },
            );
        // Flutter wraps the action sheet in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/dialog.dart:1347-1348`):
        // stamp the root so descendant runtime colour bindings resolve
        // elevated quadrants. Spawn-time values authored from `theme`
        // below stay untouched.
        commands
            .entity(root)
            .insert(CupertinoInterfaceLevelScope::elevated());
        // No `SafeAreaNode` on the root (CUP-02): Flutter's top
        // stop is `_topPadding` (a ratio curve over the view
        // padding, 8 dp in landscape), not the raw top inset the
        // foundation safe-area sync would stamp. The geometry
        // sync (`sync_cupertino_action_sheet_geometry_system`)
        // owns the root's top padding instead, gated on
        // `CupertinoActionSheetState::apply_safe_area`.
        let barrier_color =
            resolve_modal_barrier_color(theme, self.barrier_color, self.inline_preview);
        let barrier = wrapper.unwrap_or_else(|| {
            commands
                .spawn((
                    CupertinoActionSheetBarrier {
                        sheet: root,
                        dismissible: self.barrier_dismissible,
                    },
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    ChildOf(root),
                ))
                .id()
        });

        let layout = commands
            .spawn((
                CupertinoActionSheetLayout,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    // CUP-101: no top term here — the root's `_topPadding`
                    // stop (geometry sync) is the only top distance, so
                    // seeding the edge padding on top would stack 8 dp
                    // onto it. Left/right keep the 8 dp edges; the bottom
                    // floor rides the safe-area minimum below.
                    padding: UiRect::new(
                        Val::Px(ACTION_SHEET_EDGE_PADDING_DP),
                        Val::Px(ACTION_SHEET_EDGE_PADDING_DP),
                        Val::ZERO,
                        Val::Px(ACTION_SHEET_EDGE_PADDING_DP),
                    ),
                    row_gap: Val::Px(0.0),
                    ..Node::default()
                },
                // An inline preview spawns at its resting position; a
                // presented route starts translated one layout-height down
                // and slides up with the entry spring.
                UiTransform::from_translation(bevy::ui::Val2::new(
                    Val::ZERO,
                    Val::Percent(if self.inline_preview { 0.0 } else { 100.0 }),
                )),
                ChildOf(root),
            ))
            .id();
        if self.apply_safe_area {
            // Bottom inset on the sheet layout with Flutter's 8 dp
            // `SafeArea.minimum` (`cupertino/dialog.dart:1337`): the
            // synced bottom padding is `max(bottom inset, 8)`, which
            // equals the spawned 8 dp edge padding at a zero inset.
            // Flutter's inner `Padding` carries no bottom term (it is
            // set on the minimum instead) and no top term beyond
            // `_topPadding` (which the root stop owns, CUP-101), so the
            // seeded author basis mirrors that: top and bottom 0, the
            // 8 dp edges on the sides — the additive sync must not count
            // the floor (or the top stop) twice.
            commands.entity(layout).insert((
                SafeAreaNode::new().left(false).right(false).top(false),
                SafeAreaMinimum(SafeAreaInsets::new(
                    0.0,
                    0.0,
                    ACTION_SHEET_EDGE_PADDING_DP,
                    0.0,
                )),
                SafeAreaBase::new(UiRect::new(
                    Val::Px(ACTION_SHEET_EDGE_PADDING_DP),
                    Val::Px(ACTION_SHEET_EDGE_PADDING_DP),
                    Val::ZERO,
                    Val::ZERO,
                )),
            ));
        }

        let mut sheet_state = if self.inline_preview {
            CupertinoActionSheetState::settled(barrier_color, barrier, layout)
        } else {
            CupertinoActionSheetState::new(barrier_color, barrier, layout)
        };
        sheet_state.apply_safe_area = self.apply_safe_area;
        // CUP-07: the builder's fixed-duration timing lands on the
        // state (defaults: spring-timed, curve unused). The state is
        // inserted after the scroll sections spawn so their roots
        // can be recorded as the scroll hooks (CUP-07).
        sheet_state.enter_duration = self.enter_duration;
        sheet_state.exit_duration = self.exit_duration;
        sheet_state.animation_curve = self.animation_curve;
        let mut content_scrollview: Option<Entity> = None;
        let mut actions_scrollview: Option<Entity> = None;

        // Translucent sheet fill/content solved against the
        // dimmed page (see `solved_sheet_colors`).
        let (solved_sheet_background, solved_content_color) =
            solved_sheet_colors(theme, self.inline_preview);
        // Divider model inputs: the painted surface behind the
        // rules and Flutter's bare dimmed backdrop between the
        // neighbours (see `divider_paint_color`).
        let dimmed_backdrop = modal_dimmed_scaffold(theme, self.inline_preview);
        let surface_backdrop = solved_sheet_background.blend_over(dimmed_backdrop);

        if self.has_main_card() {
            let group = commands
                .spawn((
                    CupertinoActionSheetGroup,
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(Val::Px(ACTION_SHEET_CORNER_RADIUS_DP)),
                        overflow: Overflow::clip(),
                        ..Node::default()
                    },
                    CupertinoBgColor(solved_sheet_background),
                    BackgroundColor(theme.resolved_color(&solved_sheet_background)),
                    // Flutter wraps the main sheet (not the cancel
                    // card) in a 30 dp `BackdropFilter` blur clipped
                    // to 12 dp (`cupertino/dialog.dart:1312-1317`) —
                    // blur only, no saturation matrix on this path.
                    // Stock `bevy_ui` cannot paint it; the spec is
                    // stamped for a host backdrop pass.
                    bevy_ui_foundation::UiBackdropFilter::blur_only(
                        CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
                    ),
                    ChildOf(layout),
                ))
                .id();

            let has_content = self.title.is_some() || self.message.is_some();
            if has_content {
                // Flutter shares the alert dialog's scrollbar-wrapped
                // content section with the action sheet
                // (`_CupertinoAlertContentSection` returns a
                // `CupertinoScrollbar` + `SingleChildScrollView`,
                // `cupertino/dialog.dart:2040-2060`); the foundation
                // vertical `ScrollView` is the Bevy equivalent and the
                // priority column's top child shrinks first.
                let content_title = self.title.clone();
                let content_message = self.message.clone();
                let content_theme = theme.clone();
                let mut content_scroll = ScrollView::new(ScrollAxis::Vertical).show_scrollbar(true);
                content_scroll.style_mut().width = Val::Percent(100.0);
                content_scroll.style_mut().flex_shrink = 1.0;
                let content_element = AnyUiElement::from_fn(move |commands, parent| {
                    let Some(parent) = parent else {
                        return Entity::PLACEHOLDER;
                    };
                    let content = commands
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::new(
                                    Val::Px(ACTION_SHEET_CONTENT_HORIZONTAL_PADDING_DP),
                                    Val::Px(ACTION_SHEET_CONTENT_HORIZONTAL_PADDING_DP),
                                    Val::Px(ACTION_SHEET_CONTENT_VERTICAL_PADDING_DP),
                                    Val::Px(ACTION_SHEET_CONTENT_VERTICAL_PADDING_DP),
                                ),
                                row_gap: Val::Px(4.0),
                                align_items: AlignItems::Center,
                                ..Node::default()
                            },
                            ChildOf(parent),
                        ))
                        .id();
                    // Flutter centres action-sheet title and message text
                    // (the shared `_CupertinoAlertContentSection`,
                    // `cupertino/dialog.dart`).
                    if let Some(title) = &content_title {
                        // `_kActionSheetContentStyle` (`dialog.dart:74-83`):
                        // 13 pt, no tracking, no line-height multiplier.
                        let style = action_sheet_content_style(content_message.is_some());
                        let _ = spawn_modal_text(
                            commands,
                            content,
                            title,
                            &style,
                            solved_content_color,
                            &content_theme,
                            CupertinoActionSheetText {
                                role: CupertinoActionSheetTextRole::Title,
                            },
                        );
                    }
                    if let Some(message) = &content_message {
                        let style = action_sheet_content_style(content_title.is_none());
                        let _ = spawn_modal_text(
                            commands,
                            content,
                            message,
                            &style,
                            solved_content_color,
                            &content_theme,
                            CupertinoActionSheetText {
                                role: CupertinoActionSheetTextRole::Message,
                            },
                        );
                    }
                    content
                });
                let content_root = content_scroll
                    .child(content_element)
                    .spawn_into(commands, Some(group));
                commands
                    .entity(content_root)
                    .insert(CupertinoActionSheetContentScrollView);
                content_scrollview = Some(content_root);
                if !self.actions.is_empty() {
                    let content_divider = spawn_hairline_sized(
                        commands,
                        group,
                        0.0,
                        true,
                        ACTION_SHEET_DIVIDER_THICKNESS_DP,
                        false,
                        ACTION_SHEET_DIVIDER_COLOR,
                        theme,
                    );
                    // Marks the backdrop (the sheet surface) so the
                    // hairline sync paints this rule's colour by the neighbour-edge model (see `divider_paint_color`)
                    // colour; it sits outside the actions container,
                    // so the slide paint never hides it.
                    commands
                        .entity(content_divider)
                        .insert(ModalActionDividerColors {
                            normal: ACTION_SHEET_DIVIDER_COLOR,
                            hidden: ACTION_SHEET_BACKGROUND_COLOR,
                            surface_backdrop,
                            backdrop: dimmed_backdrop,
                        });
                }
            }

            if !self.actions.is_empty() {
                // Flutter scrolls the actions section
                // (`SingleChildScrollView` + `CupertinoScrollbar`,
                // `cupertino/dialog.dart:1860-1875`); the foundation
                // vertical `ScrollView` is the Bevy equivalent. Its
                // root spawns with the unconditional 84 dp floor
                // (`_kActionSheetActionsSectionMinHeight` plus the
                // divider), which the step system refines to the
                // constraint-dependent `min(84.3, bottomIntrinsic)`
                // once layout is known. The Cancel card stays outside
                // the scroller, exactly like Flutter's layout.
                let scroll_actions = self.actions.clone();
                let inline_preview = self.inline_preview;
                let scroll_theme = theme.clone();
                let mut scroll_view = ScrollView::new(ScrollAxis::Vertical).show_scrollbar(true);
                scroll_view.style_mut().width = Val::Percent(100.0);
                scroll_view.style_mut().min_height = Val::Px(
                    ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP + ACTION_SHEET_DIVIDER_THICKNESS_DP,
                );
                scroll_view.style_mut().flex_shrink = 1.0;
                let element = AnyUiElement::from_fn(move |commands, parent| {
                    let Some(parent) = parent else {
                        return Entity::PLACEHOLDER;
                    };
                    let column = commands.spawn((
                        CupertinoActionSheetActions {
                            sliding_pressed: None,
                        },
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Stretch,
                            ..Node::default()
                        },
                        ChildOf(parent),
                    ));
                    let column = column.id();
                    // Sliding tap, shared with the alert dialog:
                    // dragging over the column paints the enabled
                    // action under the pointer and releasing confirms
                    // it through `Activate` only (which the containment
                    // observer translates to
                    // `CupertinoDialogActionActivated`), exactly like
                    // Flutter's `_SlidingTapGestureRecognizer` over the
                    // action-sheet targets (`cupertino/dialog.dart:
                    // 832-835,1860-1875`).
                    observe_modal_slide_container::<
                        CupertinoActionSheetActions,
                        CupertinoActionSheetActionButton,
                    >(commands, column);
                    let last = scroll_actions.len().saturating_sub(1);
                    for (index, action) in scroll_actions.iter().enumerate() {
                        // Pressed fill takes the card radius at touched corners.
                        let border_radius = modal_pressed_radius(
                            index,
                            last,
                            false,
                            false,
                            !has_content,
                            ACTION_SHEET_CORNER_RADIUS_DP,
                        );
                        let _ = action.spawn_with_role(
                            commands,
                            column,
                            &scroll_theme,
                            false,
                            inline_preview,
                            border_radius,
                        );
                        if index != last {
                            let divider = spawn_hairline_sized(
                                commands,
                                column,
                                0.0,
                                true,
                                ACTION_SHEET_DIVIDER_THICKNESS_DP,
                                false,
                                ACTION_SHEET_DIVIDER_COLOR,
                                &scroll_theme,
                            );
                            // Action-row divider marker: the shared
                            // sliding-tap observers hide only the
                            // dividers adjacent to the pressed action
                            // (CUP-37); the content-section divider
                            // below stays unmarked.
                            commands.entity(divider).insert(ModalActionDividerColors {
                                normal: ACTION_SHEET_DIVIDER_COLOR,
                                hidden: ACTION_SHEET_BACKGROUND_COLOR,
                                surface_backdrop,
                                backdrop: dimmed_backdrop,
                            });
                        }
                    }
                    column
                });
                let scroll_root = scroll_view.child(element).spawn_into(commands, Some(group));
                commands
                    .entity(scroll_root)
                    .insert(CupertinoActionSheetActionsScrollView);
                actions_scrollview = Some(scroll_root);
            }
        }

        if let Some(cancel) = &self.cancel {
            if self.has_main_card() {
                let _ = commands
                    .spawn((
                        CupertinoActionSheetCancelGap,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(ACTION_SHEET_CANCEL_GAP_DP),
                            flex_shrink: 0.0,
                            ..Node::default()
                        },
                        Pickable::IGNORE,
                        ChildOf(layout),
                    ))
                    .id();
            }
            let cancel_card = commands
                .spawn((
                    CupertinoActionSheetCancel {
                        sliding_pressed: None,
                    },
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        border_radius: BorderRadius::all(Val::Px(
                            ACTION_SHEET_CANCEL_CORNER_RADIUS_DP,
                        )),
                        overflow: Overflow::clip(),
                        ..Node::default()
                    },
                    CupertinoBgColor(ACTION_SHEET_CANCEL_COLOR),
                    BackgroundColor(theme.resolved_color(&ACTION_SHEET_CANCEL_COLOR)),
                    ChildOf(layout),
                ))
                .id();
            // The Cancel card is a sliding-tap target too (Flutter's
            // gesture detector covers the separated card), sharing the
            // modal slide observers with its distinct pressed fill.
            observe_modal_slide_container::<
                CupertinoActionSheetCancel,
                CupertinoActionSheetActionButton,
            >(commands, cancel_card);
            let _ = cancel.spawn_with_role(
                commands,
                cancel_card,
                theme,
                true,
                self.inline_preview,
                BorderRadius::all(Val::Px(ACTION_SHEET_CANCEL_CORNER_RADIUS_DP)),
            );
        }

        sheet_state.content_scrollview = content_scrollview;
        sheet_state.actions_scrollview = actions_scrollview;
        commands.entity(root).insert(sheet_state);

        root
    }
}

impl Default for CupertinoActionSheet {
    fn default() -> Self {
        Self::new()
    }
}

/// Derives each action sheet's top stop and landscape width live.
///
/// CUP-02, following the `selection/menu/sync.rs` pattern: the
/// root's top padding is Flutter's `_topPadding`
/// ([`action_sheet_top_padding_dp`]) and the layout width caps at
/// the short screen side ([`action_sheet_short_side_width_dp`],
/// `max_width: 100%` against a narrower parent).
///
/// Size resolves media-query first, then the primary window; the
/// top inset resolves the media view padding first, then the legacy
/// `SafeAreaInsets` resource the media sync mirrors.
///
/// Unknown sizes (headless hosts) leave the spawn-time
/// `Percent(100)` width untouched; writes land only on divergence.
/// Sheets with `apply_safe_area == false` are skipped entirely.
pub fn sync_cupertino_action_sheet_geometry_system(
    media: Option<Res<MediaQueryData>>,
    insets: Option<Res<SafeAreaInsets>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    sheets: Query<(Entity, &CupertinoActionSheetState)>,
    mut root_nodes: Query<
        &mut Node,
        (
            With<CupertinoActionSheetState>,
            Without<CupertinoActionSheetLayout>,
        ),
    >,
    mut layout_nodes: Query<
        &mut Node,
        (
            With<CupertinoActionSheetLayout>,
            Without<CupertinoActionSheetState>,
        ),
    >,
) {
    let media_size = media.as_deref().map_or(Vec2::ZERO, |media| media.size);
    let window_size = windows.iter().next().map_or(Vec2::ZERO, |window| {
        Vec2::new(window.width(), window.height())
    });
    let size = Vec2::new(
        positive_or(media_size.x, window_size.x),
        positive_or(media_size.y, window_size.y),
    );
    let landscape = size.x > size.y;
    let media_top = media.as_deref().map_or(0.0, |media| media.view_padding.top);
    let inset_top = insets.as_deref().map_or(0.0, |insets| insets.top);
    let top_padding = action_sheet_top_padding_dp(landscape, positive_or(media_top, inset_top));
    let short_side = action_sheet_short_side_width_dp(size);
    for (root, state) in &sheets {
        if !state.apply_safe_area {
            continue;
        }
        if let Ok(mut node) = root_nodes.get_mut(root) {
            let expected = Val::Px(top_padding);
            if node.padding.top != expected {
                node.padding.top = expected;
            }
        }
        if short_side > 0.0
            && let Ok(mut node) = layout_nodes.get_mut(state.layout)
        {
            let expected = Val::Px(short_side);
            if node.width != expected {
                node.width = expected;
            }
            if node.max_width != Val::Percent(100.0) {
                node.max_width = Val::Percent(100.0);
            }
        }
    }
}

/// Advances every action sheet's entry or exit animation and mirrors it
/// into the barrier alpha and the layout's slide-up translation.
///
/// Also derives the actions scroller's constraint-dependent minimum
/// height ([`action_sheet_actions_min_height_dp`]) from the laid-out
/// actions column: Flutter's priority column guarantees only
/// `min(84.3, bottomIntrinsic)` (`cupertino/dialog.dart:1950,2705-2706`),
/// so a short action list keeps its intrinsic height.
pub fn step_cupertino_action_sheets_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    motion: Option<Res<UiMotionConfig>>,
    mut sheets: Query<(Entity, &mut CupertinoActionSheetState)>,
    presented_barriers: Query<&ModalDialogBarrier>,
    root_tabs: Query<Option<&TabGroup>>,
    mut barriers: Query<&mut BackgroundColor, With<CupertinoActionSheetBarrier>>,
    mut layouts: Query<&mut UiTransform, With<CupertinoActionSheetLayout>>,
    layout_nodes: Query<&bevy::ui::ComputedNode, With<CupertinoActionSheetLayout>>,
    root_nodes: Query<
        &Node,
        (
            With<CupertinoActionSheetRoot>,
            Without<CupertinoActionSheetActionsScrollView>,
        ),
    >,
    actions_columns: Query<(Entity, &bevy::ui::ComputedNode), With<CupertinoActionSheetActions>>,
    parents: Query<&ChildOf>,
    scroller_markers: Query<&CupertinoActionSheetActionsScrollView>,
    mut scroller_nodes: Query<
        &mut Node,
        (
            With<CupertinoActionSheetActionsScrollView>,
            Without<CupertinoActionSheetActions>,
        ),
    >,
    mut commands: Commands,
    ticker_gate: TickerGate,
) {
    let (dt, reduced_motion) = step_timing(time.as_deref(), theme.as_deref(), motion.as_deref());
    for (root, mut state) in &mut sheets {
        // `TickerMode` gate (WP-27-3/C-L16, ANIM-15): the progress
        // spring accrues internally, but barrier/layout writes and
        // the exit lifecycle (tab-group drop, pickable change,
        // dismissed event) wait for the resume step, which paints
        // the wall-clock position and settles in one frame. The
        // actions-column floor pass below is layout measurement,
        // not a ticker step, and stays ungated.
        if !ticker_gate.allows(root) {
            let _ = state.advance(dt, reduced_motion);
            continue;
        }
        let _ = state.advance(dt, reduced_motion);
        if let Ok(mut background) = barriers.get_mut(state.barrier) {
            let expected = state.barrier();
            if background.0 != expected {
                background.0 = expected;
            }
        }
        if let Ok(mut transform) = layouts.get_mut(state.layout) {
            // Flutter translates the whole sheet child (`FractionalTranslation`
            // over the padded sheet, `route.dart` buildTransitions), whose
            // height includes the root's `_topPadding` stop; the kit layout
            // node excludes that padding (it lives on the root), so the
            // percent travel scales by (height + top padding) / height.
            let top_padding = root_nodes
                .get(root)
                .ok()
                .and_then(|node| match node.padding.top {
                    Val::Px(value) => Some(value.max(0.0)),
                    _ => None,
                })
                .unwrap_or(0.0);
            let layout_height = layout_nodes.get(state.layout).ok().map_or(0.0, |computed| {
                computed.size().y * computed.inverse_scale_factor.max(0.0)
            });
            let percent = if layout_height > 0.0 {
                state.translate_y_percent() * (layout_height + top_padding) / layout_height
            } else {
                state.translate_y_percent()
            };
            let translation = Val::Percent(percent);
            if transform.translation.y != translation {
                transform.translation.y = translation;
            }
        }
        // Modal exit lifecycle (see `CupertinoActionSheetDismissed`):
        // while dismissing, the barrier is non-pickable and the modal
        // tab group is dropped; the settled event fires at zero.
        let presented = presented_barriers.get(state.barrier).is_ok();
        if state.progress_spring.target == 0.0 {
            if !state.exit_interaction_off {
                state.exit_interaction_off = true;
                commands.entity(root).remove::<TabGroup>();
                commands.entity(state.barrier).insert(Pickable::IGNORE);
            }
            if !state.dismissed_reported && state.is_settled_closed() {
                state.dismissed_reported = true;
                commands.trigger(CupertinoActionSheetDismissed { entity: root });
            }
        } else if presented && root_tabs.get(root).is_ok_and(|tab| tab.is_none()) {
            commands.entity(root).insert(TabGroup::modal());
            commands.entity(state.barrier).insert(Pickable {
                should_block_lower: true,
                is_hoverable: true,
            });
        }
    }

    // Constraint-dependent actions-section floor: walk each actions
    // column up to its scroller root and derive
    // `min(84.3, bottomIntrinsic)` from the laid-out column height.
    let mut min_height_updates: Vec<(Entity, f32)> = Vec::new();
    for (column, computed) in &actions_columns {
        let Some(intrinsic_height) = logical_node_size(computed).map(|size| size.y) else {
            continue;
        };
        let mut scroller = None;
        let mut current = parents.get(column).ok().map(ChildOf::parent);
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
        let min_height = action_sheet_actions_min_height_dp(intrinsic_height);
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

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp_const,
    reason = "assertions on just-spawned fixture entities and the exact Flutter constant values"
)]
mod tests {
    use super::super::action_sheet_fonts::{
        ACTION_SHEET_ACTION_FONT_SIZE, action_sheet_button_font_size,
    };
    use super::*;
    use bevy::app::App;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::observer::On;
    use bevy::ecs::resource::Resource;
    use bevy::ecs::system::ResMut;
    use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
    use bevy::math::Vec2;
    use bevy::picking::Pickable;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerPress, PointerRelease};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::ui_widgets::{ModalDialog, ModalDialogBarrier, RequestClose};
    use bevy_a11y::AccessibilityNode;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            crate::foundations::CupertinoFoundationsPlugin,
            super::super::CupertinoContainmentPlugin,
        ));
        app
    }

    fn pointer_at(position: Vec2) -> Pointer {
        let target = NormalizedRenderTarget::None {
            width: 1280,
            height: 720,
        };
        Pointer::new(PointerId::Mouse, Location { target, position })
    }

    #[test]
    fn action_sheet_root_carries_elevated_interface_level_scope() {
        // Flutter wraps the action sheet in an elevated
        // `CupertinoUserInterfaceLevel` (`cupertino/dialog.dart:1347-1348`).
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        assert_eq!(
            app.world().get::<CupertinoInterfaceLevelScope>(root),
            Some(&CupertinoInterfaceLevelScope::elevated())
        );
    }

    #[test]
    fn action_sheet_main_card_stamps_blur_only_backdrop_spec() {
        // CUP-20: Flutter wraps the main sheet in a bare 30 dp
        // `BackdropFilter` blur (`cupertino/dialog.dart:1312-1317`)
        // — no saturation matrix on this path, unlike the popup
        // surface. The cancel card carries no backdrop spec.
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("One"))
                .cancel(CupertinoActionSheetAction::new("Cancel"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let group = app
            .world_mut()
            .query_filtered::<Entity, With<CupertinoActionSheetGroup>>()
            .single(app.world())
            .unwrap();
        assert_eq!(
            app.world()
                .get::<bevy_ui_foundation::UiBackdropFilter>(group)
                .copied(),
            Some(bevy_ui_foundation::UiBackdropFilter::blur_only(
                CUPERTINO_POPUP_BACKDROP_BLUR_SIGMA_DP,
            ))
        );
        let _ = root;
    }

    #[test]
    fn presented_sheet_is_modal_and_request_close_dismisses_it() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .title("Choose")
                .action(CupertinoActionSheetAction::new("One"))
                .cancel(CupertinoActionSheetAction::new("Cancel"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let world = app.world();
        assert!(world.get::<ModalDialog>(root).is_some(), "ModalDialog root");
        assert!(world.get::<TabGroup>(root).unwrap().modal);
        let state = world.get::<CupertinoActionSheetState>(root).unwrap();
        let wrapper = state.barrier;
        assert_eq!(
            world
                .get::<CupertinoActionSheetBarrier>(wrapper)
                .unwrap()
                .sheet,
            root
        );
        assert!(world.get::<ModalDialogBarrier>(wrapper).is_some());

        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        let state = app.world().get::<CupertinoActionSheetState>(root).unwrap();
        assert_eq!(
            state.progress_spring.target, 0.0,
            "barrier RequestClose starts the reverse slide"
        );
    }

    #[test]
    fn action_sheet_dismissed_event_fires_only_when_the_exit_settles() {
        // Modal lifecycle contract (see `CupertinoActionSheetDismissed`).
        #[derive(Resource, Default)]
        struct DismissedLog(Vec<Entity>);
        fn record_dismissed(
            event: On<CupertinoActionSheetDismissed>,
            mut log: Option<ResMut<DismissedLog>>,
        ) {
            if let Some(log) = log.as_mut() {
                log.0.push(event.entity);
            }
        }
        fn settle(app: &mut App) {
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

        let mut app = test_app();
        app.world_mut().init_resource::<DismissedLog>();
        app.world_mut().add_observer(record_dismissed);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .title("Choose")
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let wrapper = app
            .world()
            .get::<CupertinoActionSheetState>(root)
            .map_or(Entity::PLACEHOLDER, |state| state.barrier);
        settle(&mut app);
        assert_eq!(app.world().resource::<DismissedLog>().0, [] as [Entity; 0],);

        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        assert!(
            app.world().resource::<DismissedLog>().0.is_empty(),
            "no settled event while the exit animates"
        );
        assert_eq!(
            app.world().get::<Pickable>(wrapper),
            Some(&Pickable::IGNORE),
            "barrier is non-pickable during the exit"
        );
        assert!(
            app.world().get::<TabGroup>(root).is_none(),
            "modal tab group is dropped during the exit"
        );

        settle(&mut app);
        assert_eq!(
            app.world().resource::<DismissedLog>().0.as_slice(),
            [root],
            "settled event fires exactly once at zero progress"
        );
    }

    #[test]
    fn sheet_action_button_accessibility_and_pressed_fill() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let _root = CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("Delete").destructive(true))
                .spawn(&mut commands, parent, &theme);
        }
        app.world_mut().flush();
        // WP-5/A-07: the action node publishes via the foundation sync.
        app.update();
        let action = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetActionButton>>();
            query
                .iter(app.world())
                .next()
                .unwrap_or(Entity::PLACEHOLDER)
        };
        let world = app.world();
        assert_eq!(world.get::<TabIndex>(action).unwrap().0, 0);
        let node = &world.get::<AccessibilityNode>(action).unwrap().0;
        assert_eq!(node.label(), Some("Delete"));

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
            theme.resolved_color(
                &super::super::action_sheet_fonts::solved_sheet_pressed_color(&theme, false)
            )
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
    #[test]
    fn barrier_press_dismisses_via_modal_dialog_plugin() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let wrapper = app
            .world()
            .get::<CupertinoActionSheetState>(root)
            .map_or(Entity::PLACEHOLDER, |state| state.barrier);
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: wrapper,
            pointer: pointer_at(Vec2::new(10.0, 10.0)),
            button: PointerButton::Primary,
            hit,
            count: 1,
        });
        app.update();
        let state = app.world().get::<CupertinoActionSheetState>(root).unwrap();
        assert_eq!(state.progress_spring.target, 0.0, "barrier press dismissed");
    }

    #[test]
    fn default_action_flag_is_stored_on_the_sheet_marker() {
        // Drift fix (shared modal action spec): the sheet marker now
        // carries `is_default_action` like the dialog marker always did.
        // No dismiss path reads the flag in either widget (the default
        // action is a label-weight/spec property, not a dismiss trigger
        // — verified by the barrier-dismiss test above starting from a
        // non-default action), so storing it changes presentation data
        // only, not behaviour.
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let _root = CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("Keep").default_action(true))
                .action(CupertinoActionSheetAction::new("Other"))
                .spawn(&mut commands, parent, &theme);
        }
        app.world_mut().flush();
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<CupertinoActionSheetActionButton>>();
        let world = app.world_mut();
        let mut flags: Vec<bool> = query
            .iter(world)
            .map(|entity| {
                world
                    .get::<CupertinoActionSheetActionButton>(entity)
                    .unwrap()
                    .is_default_action
            })
            .collect();
        flags.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(flags, vec![true, false]);
    }

    /// App with the foundation safe-area sync registered (the bundle
    /// `CupertinoPlugin` adds) and notch-style insets (top 47 —
    /// Flutter `cupertino/dialog.dart:1271`; bottom 34).
    fn safe_area_test_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy_ui_foundation::UiFoundationPlugin,
            crate::foundations::CupertinoFoundationsPlugin,
            super::super::CupertinoContainmentPlugin,
        ));
        app.insert_resource(SafeAreaInsets::new(47.0, 0.0, 34.0, 0.0));
        app
    }

    fn layout_of(app: &mut App) -> Entity {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<CupertinoActionSheetLayout>>();
        query
            .iter(app.world())
            .next()
            .unwrap_or(Entity::PLACEHOLDER)
    }

    #[test]
    fn safe_area_pads_overlay_top_and_layout_bottom() {
        // Flutter wraps the sheet in `SafeArea` with an 8 dp bottom
        // minimum (`cupertino/dialog.dart:1336-1337`): the top stop
        // is `_topPadding` (portrait notch 47 -> 47, CUP-02) owned
        // by the geometry sync (no `SafeAreaNode` on the root),
        // bottom padding is `max(34, 8)` while the spawned 8 dp
        // edges stay untouched. CUP-101: the layout carries no top
        // term of its own, so the card top sits at `_topPadding`
        // alone instead of stacking another 8 dp edge on it.
        let mut app = safe_area_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .title("Choose")
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();

        let world = app.world();
        assert!(world.get::<SafeAreaNode>(root).is_none());
        assert_eq!(world.get::<Node>(root).unwrap().padding.top, Val::Px(47.0));

        let layout = layout_of(&mut app);
        let world = app.world();
        let layout_node = world.get::<SafeAreaNode>(layout).unwrap();
        assert!(layout_node.edges.bottom);
        assert!(!layout_node.edges.top);
        let minimum = world.get::<SafeAreaMinimum>(layout).unwrap();
        assert_eq!(
            minimum.0,
            SafeAreaInsets::new(0.0, 0.0, ACTION_SHEET_EDGE_PADDING_DP, 0.0)
        );
        // Flutter's inner Padding has no bottom term and no top term
        // beyond `_topPadding`; the seeded basis keeps the additive
        // sync from counting the 8 dp floor (or the top stop) twice.
        let base = world.get::<SafeAreaBase>(layout).unwrap();
        assert_eq!(base.padding.bottom, Val::ZERO);
        assert_eq!(base.padding.top, Val::ZERO);
        assert_eq!(base.padding.left, Val::Px(ACTION_SHEET_EDGE_PADDING_DP));
        let padding = world.get::<Node>(layout).unwrap().padding;
        assert_eq!(padding.bottom, Val::Px(34.0));
        assert_eq!(padding.top, Val::ZERO);
        assert_eq!(padding.left, Val::Px(ACTION_SHEET_EDGE_PADDING_DP));
        assert_eq!(padding.right, Val::Px(ACTION_SHEET_EDGE_PADDING_DP));
    }

    #[test]
    fn safe_area_opt_out_leaves_sheet_padding_unchanged() {
        let mut app = safe_area_test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .apply_safe_area(false)
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();

        let layout = layout_of(&mut app);
        let world = app.world();
        assert!(world.get::<SafeAreaNode>(root).is_none());
        assert!(world.get::<SafeAreaNode>(layout).is_none());
        assert_eq!(world.get::<Node>(root).unwrap().padding.top, Val::ZERO);
        assert_eq!(
            world.get::<Node>(layout).unwrap().padding.bottom,
            Val::Px(ACTION_SHEET_EDGE_PADDING_DP)
        );
        // CUP-101: the layout never seeds a top term either — with no
        // root top stop the card top is the host's own padding alone.
        assert_eq!(world.get::<Node>(layout).unwrap().padding.top, Val::ZERO);
    }

    #[test]
    fn action_sheet_top_padding_matches_flutter_curve() {
        // CUP-02 (`cupertino/dialog.dart:1250-1288`): landscape is
        // always the 8 dp edge padding; portrait follows the
        // clamped ratio curve (47 -> 1.0, 59 -> 54/59), rounded
        // and floored at the 20 dp dialog edge padding.
        assert_eq!(action_sheet_top_padding_dp(true, 0.0), 8.0);
        assert_eq!(action_sheet_top_padding_dp(true, 59.0), 8.0);
        assert_eq!(action_sheet_top_padding_dp(false, 0.0), 20.0);
        assert_eq!(action_sheet_top_padding_dp(false, 20.0), 20.0);
        assert_eq!(action_sheet_top_padding_dp(false, 47.0), 47.0);
        // On the curve segment: ratio 0.9576 at 53 dp -> 50.75 -> 51.
        assert_eq!(action_sheet_top_padding_dp(false, 53.0), 51.0);
        // Mid-curve: ratio lerp at 56 dp -> 52.45 -> rounds to 52.
        assert_eq!(action_sheet_top_padding_dp(false, 56.0), 52.0);
        assert_eq!(action_sheet_top_padding_dp(false, 59.0), 54.0);
        // Past the curve the ratio stays 54/59: 100 * 54/59 = 91.5 -> 92.
        assert_eq!(action_sheet_top_padding_dp(false, 100.0), 92.0);
        assert_eq!(action_sheet_top_padding_dp(false, f32::NAN), 20.0);
        // Short side (`cupertino/dialog.dart:1331-1334`).
        assert_eq!(
            action_sheet_short_side_width_dp(Vec2::new(393.0, 852.0)),
            393.0
        );
        assert_eq!(
            action_sheet_short_side_width_dp(Vec2::new(852.0, 393.0)),
            393.0
        );
        assert_eq!(
            action_sheet_short_side_width_dp(Vec2::new(500.0, 500.0)),
            500.0
        );
        assert_eq!(action_sheet_short_side_width_dp(Vec2::ZERO), 0.0);
    }

    #[test]
    fn action_sheet_geometry_follows_media_orientation_live() {
        // CUP-02: the geometry sync derives the top stop and the
        // short-side width from `MediaQueryData` every frame, so
        // rotation and inset changes land live (menu-sync pattern).
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy_ui_foundation::UiFoundationPlugin,
            crate::foundations::CupertinoFoundationsPlugin,
            super::super::CupertinoContainmentPlugin,
        ));
        let media = MediaQueryData {
            size: Vec2::new(393.0, 852.0),
            view_padding: SafeAreaInsets::new(59.0, 0.0, 34.0, 0.0),
            ..MediaQueryData::default()
        };
        app.insert_resource(media);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        app.update();
        let layout = layout_of(&mut app);
        // Portrait capsule (view padding 59): top stop 54, full width.
        assert_eq!(
            app.world().get::<Node>(root).unwrap().padding.top,
            Val::Px(54.0)
        );
        assert_eq!(
            app.world().get::<Node>(layout).unwrap().width,
            Val::Px(393.0)
        );

        // Rotate to landscape: top stop collapses to the 8 dp edge
        // padding and the width caps at the short side (393).
        let mut media = app.world().resource::<MediaQueryData>().clone();
        media.size = Vec2::new(852.0, 393.0);
        media.view_padding = SafeAreaInsets::new(0.0, 0.0, 34.0, 0.0);
        app.insert_resource(media);
        app.update();
        assert_eq!(
            app.world().get::<Node>(root).unwrap().padding.top,
            Val::Px(8.0)
        );
        let node = app.world().get::<Node>(layout).unwrap();
        assert_eq!(node.width, Val::Px(393.0));
        assert_eq!(node.max_width, Val::Percent(100.0));
        // CUP-101: the landscape card top is the root stop alone
        // (8 dp), not 8 + a stacked layout edge (16 dp).
        assert_eq!(node.padding.top, Val::ZERO);

        // A larger landscape surface widens the sheet to its height.
        let mut media = app.world().resource::<MediaQueryData>().clone();
        media.size = Vec2::new(1024.0, 768.0);
        app.insert_resource(media);
        app.update();
        assert_eq!(
            app.world().get::<Node>(layout).unwrap().width,
            Val::Px(768.0)
        );
        assert_eq!(
            app.world().get::<Node>(root).unwrap().padding.top,
            Val::Px(8.0)
        );
    }

    #[test]
    fn action_sheet_constants_match_flutter_table() {
        // Main card radius 12, Cancel radius 14, divider 0.3
        // (`cupertino/dialog.dart:85,106,1324,1688`).
        assert_eq!(ACTION_SHEET_CORNER_RADIUS_DP, 12.0);
        assert_eq!(ACTION_SHEET_CANCEL_CORNER_RADIUS_DP, 14.0);
        assert_eq!(ACTION_SHEET_DIVIDER_THICKNESS_DP, 0.3);
        assert_eq!(ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP, 84.0);
        // Pressed fills carry Flutter's alpha bytes.
        let theme = CupertinoThemeData::default();
        assert_eq!(
            theme.resolved_color(&ACTION_SHEET_ACTION_PRESSED_COLOR),
            Color::srgba_u8(0xE0, 0xE0, 0xE0, 0xCA)
        );
        assert_eq!(
            theme.resolved_color(&ACTION_SHEET_CANCEL_PRESSED_COLOR),
            Color::srgb_u8(0xEC, 0xEC, 0xEC)
        );
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one cohesive spawn asserted field by field against the Flutter constant table"
    )]
    fn action_sheet_radii_dividers_scroll_and_pressed_colours() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let _root = CupertinoActionSheet::new()
                .title("Choose")
                .action(CupertinoActionSheetAction::new("One"))
                .action(CupertinoActionSheetAction::new("Two"))
                .cancel(CupertinoActionSheetAction::new("Cancel"))
                .spawn(&mut commands, parent, &theme);
        }
        app.world_mut().flush();
        let group = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetGroup>>();
            query.iter(app.world()).next().expect("main card")
        };
        assert_eq!(
            app.world()
                .get::<Node>(group)
                .unwrap()
                .border_radius
                .top_left
                .x,
            Val::Px(12.0)
        );
        let cancel_card = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetCancel>>();
            query.iter(app.world()).next().expect("cancel card")
        };
        assert_eq!(
            app.world()
                .get::<Node>(cancel_card)
                .unwrap()
                .border_radius
                .top_left
                .x,
            Val::Px(14.0)
        );
        // Actions live in a foundation ScrollView floored at 84 dp +
        // the 0.3 divider (`cupertino/dialog.dart:1950`).
        let scroller = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetActionsScrollView>>();
            query.iter(app.world()).next().expect("actions scroller")
        };
        assert!(
            app.world()
                .get::<bevy_ui_foundation::ScrollViewState>(scroller)
                .is_some()
        );
        assert_eq!(
            app.world().get::<Node>(scroller).unwrap().min_height,
            Val::Px(ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP + ACTION_SHEET_DIVIDER_THICKNESS_DP)
        );
        // The hairline between the two actions is 0.3 dp thick.
        let hairlines: Vec<Entity> = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<crate::components::containment::CupertinoHairline>>(
                );
            query.iter(app.world()).collect()
        };
        assert!(
            hairlines.iter().any(|hairline| {
                app.world()
                    .get::<crate::components::containment::CupertinoHairline>(*hairline)
                    .is_some_and(|marker| marker.thickness_dp == ACTION_SHEET_DIVIDER_THICKNESS_DP)
            }),
            "expected a 0.3 dp action-sheet divider"
        );

        // Cancel paints its own pressed colour; main actions paint
        // the translucent pressed fill.
        let buttons: Vec<Entity> = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetActionButton>>();
            query.iter(app.world()).collect()
        };
        let hit = HitData::new(Entity::PLACEHOLDER, 0.0, None, None);
        for button in buttons {
            let is_cancel = app
                .world()
                .get::<CupertinoActionSheetActionButton>(button)
                .is_some_and(|marker| marker.is_cancel);
            app.world_mut().trigger(PointerPress {
                entity: button,
                pointer: pointer_at(Vec2::new(10.0, 10.0)),
                button: PointerButton::Primary,
                hit: hit.clone(),
                count: 1,
            });
            app.update();
            let expected = if is_cancel {
                theme.resolved_color(&ACTION_SHEET_CANCEL_PRESSED_COLOR)
            } else {
                theme.resolved_color(
                    &super::super::action_sheet_fonts::solved_sheet_pressed_color(&theme, false),
                )
            };
            assert_eq!(
                app.world().get::<BackgroundColor>(button).unwrap().0,
                expected,
                "is_cancel={is_cancel}"
            );
            app.world_mut().trigger(PointerRelease {
                entity: button,
                pointer: pointer_at(Vec2::new(10.0, 10.0)),
                button: PointerButton::Primary,
                hit: hit.clone(),
            });
            app.update();
        }
    }

    #[test]
    fn action_sheet_barrier_dismissible_false_keeps_sheet_presented() {
        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoActionSheet::new()
                .barrier_dismissible(false)
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let wrapper = app
            .world()
            .get::<CupertinoActionSheetState>(root)
            .map_or(Entity::PLACEHOLDER, |state| state.barrier);
        app.world_mut().trigger(RequestClose { source: wrapper });
        app.update();
        assert_eq!(
            app.world()
                .get::<CupertinoActionSheetState>(root)
                .unwrap()
                .progress_spring
                .target,
            1.0,
            "non-dismissible barrier leaves the sheet presented"
        );
    }

    #[test]
    fn action_sheet_button_font_size_matches_flutter_table() {
        use bevy::text::{FontSize, TextFont};

        // `_buttonFontSize` (`cupertino/dialog.dart:1542-1559`): body
        // 14/15/16/17 -> 21, 19 -> 23, 21 -> 24, 24 -> 24, beyond the
        // body size itself; mid sizes interpolate piecewise-linearly.
        for (body, expected) in [
            (14.0, 21.0),
            (17.0, 21.0),
            (18.0, 22.0),
            (19.0, 23.0),
            (20.0, 23.5),
            (21.0, 24.0),
            (23.0, 24.0),
            (24.0, 24.0),
            (28.0, 28.0),
            (34.0, 34.0),
        ] {
            let actual = action_sheet_button_font_size(body);
            assert!(
                (actual - expected).abs() < 1e-4,
                "body {body}: button font {actual} vs Flutter {expected}"
            );
        }
        assert_eq!(ACTION_SHEET_ACTION_FONT_SIZE, 21.0);
        // Spawned label sizes follow the table through the theme
        // scale: scale 1 -> 21 pt, 1.5 -> body 25.5 -> 25.5 pt,
        // 2 -> body 34 -> 34 pt. Vertical padding follows
        // `1.8 + fontSize * 0.4` (`cupertino/dialog.dart:1583-1585`),
        // i.e. 10.2 dp at scale 1.
        for (scale, expected_px) in [(1.0, 21.0), (1.5, 25.5), (2.0, 34.0)] {
            let mut app = test_app();
            let theme = CupertinoThemeData::default().with_text_scale(scale);
            let actual = action_sheet_button_font_size_for_theme(&theme);
            assert!(
                (actual - expected_px).abs() < 1e-4,
                "scale {scale}: table font {actual} vs {expected_px}"
            );
            {
                let mut commands = app.world_mut().commands();
                let parent = commands.spawn(Node::default()).id();
                let _root = CupertinoActionSheet::new()
                    .action(CupertinoActionSheetAction::new("One"))
                    .spawn(&mut commands, parent, &theme);
            }
            app.world_mut().flush();
            let mut query = app.world_mut().query::<&TextFont>();
            let font_size = query
                .iter(app.world())
                .next()
                .expect("action label")
                .font_size;
            assert_eq!(
                font_size,
                FontSize::Px(expected_px),
                "scale {scale}: spawned label"
            );
            if (scale - 1.0).abs() < f32::EPSILON {
                let button = {
                    let mut query = app
                        .world_mut()
                        .query_filtered::<Entity, With<CupertinoActionSheetActionButton>>();
                    query.iter(app.world()).next().expect("action button")
                };
                let padding_top = app.world().get::<Node>(button).unwrap().padding.top;
                let top = match padding_top {
                    Val::Px(top) => top,
                    _ => f32::NAN,
                };
                assert!(
                    (top - 10.2).abs() < 1e-4,
                    "scale-1 vertical padding {top} vs Flutter 10.2"
                );
            }
        }
    }

    #[test]
    fn action_sheet_actions_min_height_is_constraint_dependent() {
        // Effective floor `min(84.3, bottomIntrinsic)`
        // (`cupertino/dialog.dart:1950,2705-2706`).
        let approx = |actual: f32, expected: f32| (actual - expected).abs() < 1e-4;
        assert!(approx(action_sheet_actions_min_height_dp(57.47), 57.47));
        assert!(approx(
            action_sheet_actions_min_height_dp(120.0),
            ACTION_SHEET_ACTIONS_SECTION_MIN_HEIGHT_DP + ACTION_SHEET_DIVIDER_THICKNESS_DP
        ));
        assert_eq!(action_sheet_actions_min_height_dp(0.0), 0.0);
    }

    #[test]
    fn action_sheet_content_and_actions_scrollers_show_scrollbars() {
        // Flutter wraps the shared content section and the actions
        // section in `CupertinoScrollbar` + `SingleChildScrollView`
        // (`cupertino/dialog.dart:1871-1875,2040-2060`).
        use bevy_ui_foundation::ScrollViewScrollbarTrack;

        let mut app = test_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let _root = CupertinoActionSheet::new()
                .title("Choose")
                .action(CupertinoActionSheetAction::new("One"))
                .spawn(&mut commands, parent, &theme);
        }
        app.world_mut().flush();
        app.update();
        let content_scroller = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetContentScrollView>>();
            query.iter(app.world()).next().expect("content scroller")
        };
        assert!(
            app.world()
                .get::<bevy_ui_foundation::ScrollViewState>(content_scroller)
                .is_some()
        );
        let tracks = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<ScrollViewScrollbarTrack>>();
            query.iter(app.world()).collect::<Vec<_>>()
        };
        assert_eq!(
            tracks.len(),
            2,
            "content and actions scrollers each spawn a scrollbar track"
        );
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one cohesive sliding-tap scenario asserted step by step"
    )]
    fn sliding_tap_over_action_sheet_actions_paints_and_activates_once() {
        use crate::components::containment::CupertinoDialogActionActivated;
        use bevy::ecs::observer::On;
        use bevy::ecs::resource::Resource;
        use bevy::ecs::system::ResMut;
        use bevy::picking::events::{
            PointerDrag as TestPointerDrag, PointerDragEnd as TestPointerDragEnd,
        };
        use bevy::ui::{ComputedNode, UiGlobalTransform};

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

        let mut app = test_app();
        app.world_mut().init_resource::<ActivatedLog>();
        app.world_mut().add_observer(record_activated);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let _root = CupertinoActionSheet::new()
                .action(CupertinoActionSheetAction::new("One"))
                .action(CupertinoActionSheetAction::new("Off").enabled(false))
                .spawn(&mut commands, parent, &theme);
        }
        app.world_mut().flush();
        let buttons: Vec<Entity> = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetActionButton>>();
            query.iter(app.world()).collect()
        };
        assert_eq!(buttons.len(), 2);
        let (enabled, disabled) = if app
            .world()
            .get::<CupertinoActionSheetActionButton>(buttons[0])
            .is_some_and(|marker| marker.enabled)
        {
            (buttons[0], buttons[1])
        } else {
            (buttons[1], buttons[0])
        };
        for (action, center_y) in [(enabled, 30.0), (disabled, 90.0)] {
            app.world_mut().entity_mut(action).insert((
                ComputedNode {
                    size: Vec2::new(200.0, 60.0),
                    inverse_scale_factor: 1.0,
                    ..ComputedNode::default()
                },
                UiGlobalTransform::from_xy(100.0, center_y),
            ));
        }
        let column = {
            let mut query = app
                .world_mut()
                .query_filtered::<Entity, With<CupertinoActionSheetActions>>();
            query.iter(app.world()).next().expect("actions column")
        };
        // Sliding onto the disabled action paints and confirms nothing.
        app.world_mut().trigger(TestPointerDrag {
            entity: column,
            pointer: pointer_at(Vec2::new(100.0, 90.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(100.0, 90.0),
            delta: Vec2::new(100.0, 90.0),
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(disabled).unwrap().0,
            Color::NONE,
            "a disabled sheet action is never slide-painted"
        );
        app.world_mut().trigger(TestPointerDragEnd {
            entity: column,
            pointer: pointer_at(Vec2::new(100.0, 90.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(100.0, 90.0),
        });
        app.update();
        assert!(
            app.world().resource::<ActivatedLog>().0.is_empty(),
            "releasing over a disabled sheet action emits nothing"
        );
        // Sliding onto the enabled action paints the pressed fill and
        // confirms exactly once (through `Activate` only).
        app.world_mut().trigger(TestPointerDrag {
            entity: column,
            pointer: pointer_at(Vec2::new(100.0, 30.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(100.0, 30.0),
            delta: Vec2::new(100.0, 30.0),
        });
        app.update();
        assert_eq!(
            app.world().get::<BackgroundColor>(enabled).unwrap().0,
            theme.resolved_color(
                &super::super::action_sheet_fonts::solved_sheet_pressed_color(&theme, false)
            ),
            "sliding onto the enabled action presses it"
        );
        app.world_mut().trigger(TestPointerDragEnd {
            entity: column,
            pointer: pointer_at(Vec2::new(100.0, 30.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(100.0, 30.0),
        });
        app.update();
        assert_eq!(
            app.world().resource::<ActivatedLog>().0.as_slice(),
            [enabled],
            "the enabled slide confirms exactly once"
        );
        assert_eq!(
            app.world().get::<BackgroundColor>(enabled).unwrap().0,
            Color::NONE,
            "fill restores after the sliding release"
        );
    }
}

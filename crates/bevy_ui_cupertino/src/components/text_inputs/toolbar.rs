//! Text-editing chrome for Cupertino text fields: the iOS text selection
//! toolbar (builder, spawn, show transition, button paint and actions) and
//! the caret blink/geometry step system.

use bevy::clipboard::Clipboard;
use bevy::input_focus::AcquireFocus;
use bevy_ui_foundation::numeric::positive_or;

use super::keyboard::{
    copy_selection_to_clipboard, cut_selection_to_clipboard, paste_clipboard_into_field,
    select_all_text,
};
use super::text_field_scroll::line_height_dp_for_value;
use super::{
    Activate, AlignItems, BackgroundColor, BorderRadius, CARET_HEIGHT_BONUS_DP, CARET_WIDTH_DP,
    ChildOf, Color, Commands, Component, CupertinoBgColor, CupertinoColors,
    CupertinoNativeTextInput, CupertinoTextColor, CupertinoTextFieldCaret,
    CupertinoTextFieldClearButton, CupertinoTextFieldState, CupertinoTextFieldValueText,
    CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionFormFactor, CupertinoThemeData, Display, EasingCurve, Entity,
    FlexDirection, InputFocus, JustifyContent, Node, On, Pickable, PositionType, Query, Res,
    ResMut, Rot2, TEXT_FIELD_LINE_HEIGHT_FACTOR, TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP,
    TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP, TEXT_SELECTION_TOOLBAR_BACKGROUND_COLOR,
    TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP, TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP,
    TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP, TEXT_SELECTION_TOOLBAR_DIVIDER_COLOR,
    TEXT_SELECTION_TOOLBAR_ENTRY_SCALE, TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP,
    TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP, TEXT_SELECTION_TOOLBAR_PRESSED_COLOR,
    TEXT_SELECTION_TOOLBAR_RADIUS_DP, TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP,
    TEXT_SELECTION_TOOLBAR_TEXT_COLOR, TEXT_SELECTION_TOOLBAR_TRANSITION_SECS, Text, TextColor,
    Time, TimedCurve, UiOpacity, UiRect, UiTransform, Val, Val2, Without, hairline_width_dp,
    spawn_text_node,
};
use crate::components::actions::{
    CupertinoButton, CupertinoButtonLabel, CupertinoButtonSize, CupertinoButtonState,
    button_semantics,
};
use crate::components::shared::reduced_motion;
use crate::foundations::localization::CupertinoLocalizations;
use crate::foundations::localization_scope::CupertinoLocalizationInputs;
use bevy::picking::events::{PointerCancel, PointerOut, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::text::{ComputedTextBlock, TextLayoutInfo};
use bevy::ui::ComputedNode;
use bevy::ui_widgets::Button;
use bevy_ui_foundation::{DimmedColors, TextSelectionPolicy, UiMotionConfig, edit_now_ms};

// ---------------------------------------------------------------------------
// Text selection toolbar
// ---------------------------------------------------------------------------

/// Root marker of a [`CupertinoTextSelectionToolbar`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarRoot;

/// Show animation of a spawned [`CupertinoTextSelectionToolbar`]: a 125 ms
/// fade (`FadeTransition` + `AnimatedSize` in Flutter, C63). There is no
/// scale animation: [`Self::scale`] stays at the entry scale `1.0`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoTextSelectionToolbarState {
    /// Linear 125 ms show transition.
    pub progress: TimedCurve,
}

impl Default for CupertinoTextSelectionToolbarState {
    fn default() -> Self {
        Self::new()
    }
}

impl CupertinoTextSelectionToolbarState {
    /// Creates an entering toolbar (opacity 0, scale 1.0).
    #[must_use]
    pub fn new() -> Self {
        Self {
            progress: TimedCurve::new(
                0.0,
                1.0,
                TEXT_SELECTION_TOOLBAR_TRANSITION_SECS,
                EasingCurve::Linear,
            ),
        }
    }

    /// Current opacity (`0.0..=1.0`, linear over 125 ms).
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.progress.value().clamp(0.0, 1.0)
    }

    /// Current scale: always [`TEXT_SELECTION_TOOLBAR_ENTRY_SCALE`] (1.0);
    /// Flutter's toolbar entry has no scale component (C63).
    #[must_use]
    pub fn scale(&self) -> f32 {
        let t = self.progress.progress().clamp(0.0, 1.0);
        let decelerated = (1.0 - t).mul_add(-(1.0 - t), 1.0);
        (1.0 - TEXT_SELECTION_TOOLBAR_ENTRY_SCALE)
            .mul_add(decelerated, TEXT_SELECTION_TOOLBAR_ENTRY_SCALE)
    }

    /// Advances the show transition and reports whether it changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.progress.step(dt_secs, reduced_motion)
    }
}

/// Button of a [`CupertinoTextSelectionToolbar`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarButton {
    /// Owning toolbar entity.
    pub toolbar: Entity,
    /// Action performed by this button.
    pub action: CupertinoTextSelectionActionKind,
}

/// Paint state of one toolbar button (C63).
///
/// The toolbar step system mirrors it into the button background
/// (pressed colour) and label colour (inactive grey while disabled),
/// following Flutter's `CupertinoTextSelectionToolbarButton` painting.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarButtonState {
    /// Whether the pointer is currently pressing the button.
    pub pressed: bool,
    /// Whether the action is disabled for the focused field (secure
    /// fields disable Cut/Copy, read-only fields disable
    /// Cut/Paste/Undo/Redo, disabled fields disable everything).
    pub disabled: bool,
    /// Whether the pointer hovers the button. Only the desktop
    /// toolbar's buttons stamp this (WP-23-11/CUP-08; Flutter's
    /// `CupertinoDesktopTextSelectionToolbarButton` paints the
    /// primary colour under hover,
    /// `cupertino/desktop_text_selection_toolbar_button.dart:79-96,115-128`);
    /// the mobile bar never sets it.
    pub hovered: bool,
}

/// Divider between two toolbar buttons; its width is one hairline
/// (`1 / devicePixelRatio`, via C50's `inverse_scale_factor` method)
/// rather than a fixed pixel.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarDivider {
    /// Owning toolbar entity.
    pub toolbar: Entity,
}

/// Label child of a toolbar button, repainted by the toolbar step
/// system for the pressed/disabled states.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CupertinoTextSelectionToolbarButtonLabel {
    /// Action of the owning button (its enablement keys the label paint).
    pub(super) action: CupertinoTextSelectionActionKind,
    /// Owning button entity (its hover state keys the desktop label
    /// paint, WP-23-11/CUP-08).
    pub(super) button: Entity,
}

/// Builder for the iOS text selection toolbar.
///
/// The bar is anchored to a rect: by default its bottom edge sits
/// [`TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP`] above the rect's top edge; with
/// [`Self::prefer_above`] set to `false` it is placed below the rect instead.
/// Each button emits one group-local [`CupertinoTextSelectionAction`] on the
/// toolbar entity.
#[derive(Debug, Clone)]
pub struct CupertinoTextSelectionToolbar {
    anchor: bevy::math::Rect,
    actions: Vec<CupertinoTextSelectionActionKind>,
    button_height_override: Option<f32>,
    button_padding_x_dp: f32,
    button_padding_y_dp: f32,
    screen_size: Option<bevy::math::Vec2>,
    pub(super) radius_dp: f32,
    prefer_above: bool,
}

impl CupertinoTextSelectionToolbar {
    /// Creates a toolbar anchored to `anchor` with all four actions.
    #[must_use]
    pub fn new(anchor: bevy::math::Rect) -> Self {
        Self {
            anchor,
            actions: CupertinoTextSelectionActionKind::ALL.to_vec(),
            button_height_override: None,
            button_padding_x_dp: TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_X_DP,
            button_padding_y_dp: TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP,
            screen_size: None,
            radius_dp: TEXT_SELECTION_TOOLBAR_RADIUS_DP,
            prefer_above: true,
        }
    }

    /// Replaces the anchor rect.
    #[must_use]
    pub const fn anchor(mut self, anchor: bevy::math::Rect) -> Self {
        self.anchor = anchor;
        self
    }

    /// Replaces the action list, in toolbar order.
    #[must_use]
    pub fn actions(
        mut self,
        actions: impl IntoIterator<Item = CupertinoTextSelectionActionKind>,
    ) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Appends one action.
    #[must_use]
    pub fn action(mut self, action: CupertinoTextSelectionActionKind) -> Self {
        self.actions.push(action);
        self
    }

    /// Drops every action the central selection policy refuses for
    /// the field (found-text-input WP-3/T24), preserving toolbar
    /// order — e.g. a read-only secure field gets an empty toolbar, a
    /// read-only field keeps Copy + Select All, and a secure writable
    /// field keeps Paste + Select All (Flutter's default
    /// `ToolbarOptions`, `editable_text.dart:965-981`).
    #[must_use]
    pub fn retaining_allowed_with(mut self, policy: TextSelectionPolicy) -> Self {
        self.actions.retain(|action| action.allowed_by(policy));
        self
    }

    /// Positions the bar above (`true`) or below (`false`) the anchor.
    #[must_use]
    pub const fn prefer_above(mut self, above: bool) -> Self {
        self.prefer_above = above;
        self
    }

    /// Overrides the button height in logical pixels, bypassing the
    /// padding-derived height (legacy explicit height).
    #[must_use]
    pub const fn button_height(mut self, height_dp: f32) -> Self {
        self.button_height_override = Some(height_dp.max(0.0));
        self
    }

    /// Sets the horizontal button padding in logical pixels (Flutter
    /// `_kToolbarButtonPadding` horizontal, default `16`).
    #[must_use]
    pub const fn button_padding_x(mut self, padding_dp: f32) -> Self {
        self.button_padding_x_dp = padding_dp.max(0.0);
        self
    }

    /// Sets the vertical button padding in logical pixels (Flutter
    /// `_kToolbarButtonPadding` vertical, default `18`); the derived
    /// button height follows it.
    #[must_use]
    pub const fn button_padding_y(mut self, padding_dp: f32) -> Self {
        self.button_padding_y_dp = padding_dp.max(0.0);
        self
    }

    /// Provides the viewport size used to clamp the toolbar anchor
    /// `8` dp (`kToolbarScreenPadding`) from every screen edge, like
    /// Flutter's `TextSelectionToolbarLayoutDelegate` (C63). Without a
    /// size the anchor is unclamped, as before.
    #[must_use]
    pub const fn screen_size(mut self, size: bevy::math::Vec2) -> Self {
        self.screen_size = Some(size);
        self
    }

    /// The effective button height in logical pixels: the explicit
    /// override when set, else `2 * vertical padding + label line`
    /// (Flutter derives the height from its button padding, C63).
    #[must_use]
    pub const fn effective_button_height(&self) -> f32 {
        match self.button_height_override {
            Some(height) => height,
            None => 2.0_f32.mul_add(
                self.button_padding_y_dp - TEXT_SELECTION_TOOLBAR_BUTTON_PADDING_Y_DP,
                TEXT_SELECTION_TOOLBAR_BUTTON_HEIGHT_DP,
            ),
        }
    }

    /// Overrides the corner radius in logical pixels.
    #[must_use]
    pub const fn border_radius(mut self, radius_dp: f32) -> Self {
        self.radius_dp = radius_dp.max(0.0);
        self
    }

    /// Anchor point the toolbar centres on: the middle of the anchor's top
    /// edge when placed above, of its bottom edge when placed below.
    ///
    /// Flutter's `TextSelectionToolbarLayoutDelegate.getPositionForChild`
    /// centres the toolbar horizontally on the anchor point
    /// (`centerOn(anchor.dx, childSize.width, size.width)`); [`Self::spawn`]
    /// applies the matching `-50 %` self-translation, so the point lands at
    /// the toolbar's centre (where the arrow tip points).
    #[must_use]
    pub const fn anchor_point(&self) -> bevy::math::Vec2 {
        let center_x = f32::midpoint(self.anchor.min.x, self.anchor.max.x);
        // C63: keep the arrow tip inside the 8 dp screen padding when the
        // host supplied a viewport size.
        let center_x = match self.screen_size {
            Some(size)
                if size.x.is_finite()
                    && size.x > 2.0 * TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP =>
            {
                center_x.clamp(
                    TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP,
                    size.x - TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP,
                )
            }
            _ => center_x,
        };
        if self.prefer_above {
            bevy::math::Vec2::new(center_x, self.anchor.min.y)
        } else {
            bevy::math::Vec2::new(center_x, self.anchor.max.y)
        }
    }

    /// Top-left offset of the toolbar for its anchor.
    ///
    /// The returned `x` is the anchor point's centre x: the spawned root
    /// translates itself by `-50 %` of its own width, so the painted bar is
    /// centred on the anchor point rather than starting at it.
    #[must_use]
    pub fn anchor_origin(&self) -> bevy::math::Vec2 {
        let height = self.effective_button_height();
        let anchor = self.anchor_point();
        let origin = if self.prefer_above {
            bevy::math::Vec2::new(
                anchor.x,
                anchor.y - height - TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP,
            )
        } else {
            bevy::math::Vec2::new(anchor.x, anchor.y + TEXT_SELECTION_TOOLBAR_ANCHOR_GAP_DP)
        };
        // C63: clamp the whole bar inside the 8 dp screen padding when a
        // viewport size is known.
        match self.screen_size {
            Some(size)
                if size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > height =>
            {
                let max_y = (size.y - height - TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP)
                    .max(TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP);
                bevy::math::Vec2::new(
                    origin.x,
                    origin
                        .y
                        .clamp(TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP, max_y),
                )
            }
            _ => origin,
        }
    }

    /// Spawns the toolbar under `parent` and returns the toolbar entity.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the toolbar subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let origin = self.anchor_origin();
        let arrow_height = TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP;
        let button_height = self.effective_button_height();
        let bar_height = (button_height - arrow_height).max(0.0);
        let (bar_margin, arrow_top) = if self.prefer_above {
            (UiRect::default(), bar_height - 5.0)
        } else {
            (UiRect::top(Val::Px(arrow_height)), 2.0)
        };
        let background = theme.resolved_color(&TEXT_SELECTION_TOOLBAR_BACKGROUND_COLOR);
        // The root occupies the full shape height so `anchor_origin` stays
        // exact. Flutter clips a 7 dp arrow out of the buttons' padded height,
        // so the painted bar is `height - arrow` with the pointer beside it.
        let toolbar = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(origin.x),
                    top: Val::Px(origin.y),
                    height: Val::Px(button_height),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::FlexStart,
                    ..Node::default()
                },
                CupertinoTextSelectionToolbarRoot,
                // WP-23-11/CUP-08: the step system reads the form
                // factor off the root to select its button paint
                // (mobile pressed colour vs desktop hover paint).
                CupertinoTextSelectionFormFactor::Mobile,
                CupertinoTextSelectionToolbarState::new(),
                UiOpacity(0.0),
                // Centre the bar on the anchor point (Flutter's `centerOn`
                // delegate): percent translations resolve against the node's
                // own size, so -50 % of the root width puts the anchor x at
                // the toolbar's centre-top. The entry-step system only
                // rewrites `scale`, preserving this translation.
                UiTransform {
                    translation: Val2::percent(-50.0, 0.0),
                    scale: bevy::math::Vec2::splat(TEXT_SELECTION_TOOLBAR_ENTRY_SCALE),
                    rotation: Rot2::IDENTITY,
                },
                ChildOf(parent),
            ))
            .observe(keep_field_focus)
            .id();
        let bar = commands
            .spawn((
                Node {
                    height: Val::Px(bar_height),
                    margin: bar_margin,
                    // RTL spawn: action order mirrors the reading direction.
                    flex_direction: crate::components::shared::rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(self.radius_dp)),
                    ..Node::default()
                },
                BackgroundColor(background),
                ChildOf(toolbar),
            ))
            .id();
        // Pointer arrow: a square rotated 45 degrees whose outer half shows
        // beyond the bar (Flutter's `_kToolbarArrowSize` 14x7 triangle). Its
        // tip sits at the anchor point, which the centred root maps to the
        // bar's horizontal centre (`arrowTipX` clamped to the anchor in
        // Flutter; here the unclamped centre, since the root has no screen
        // bounds to clamp against). The square's side derives from the
        // arrow-height constant: the visible half-diagonal of a square
        // rotated 45° is `side / √2`, so the tip stands exactly
        // `TEXT_SELECTION_TOOLBAR_ARROW_HEIGHT_DP` (7 dp, side ≈ 9.9 dp)
        // proud of the bar — the former hard-coded 10×10/-5 geometry.
        let arrow_side = arrow_height * std::f32::consts::SQRT_2;
        commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(arrow_top),
                width: Val::Px(arrow_side),
                height: Val::Px(arrow_side),
                ..Node::default()
            },
            UiTransform {
                translation: Val2::px(-arrow_side * 0.5, 0.0),
                scale: bevy::math::Vec2::ONE,
                rotation: Rot2::radians(std::f32::consts::FRAC_PI_4),
            },
            BackgroundColor(background),
            Pickable::IGNORE,
            ChildOf(toolbar),
        ));

        for (index, action) in self.actions.iter().copied().enumerate() {
            if index > 0 {
                commands.spawn((
                    Node {
                        // Spawned at 1.0; the toolbar step system rewrites
                        // it to the C50 hairline once layout publishes the
                        // node's inverse scale factor.
                        width: Val::Px(1.0),
                        height: Val::Percent(100.0),
                        ..Node::default()
                    },
                    CupertinoBgColor(TEXT_SELECTION_TOOLBAR_DIVIDER_COLOR),
                    CupertinoTextSelectionToolbarDivider { toolbar },
                    ChildOf(bar),
                ));
            }
            // Flutter's toolbar button builds a real `CupertinoButton`
            // (`cupertino/text_selection_toolbar_button.dart:127-136`):
            // transparent fill (the pressed colour is painted by the
            // toolbar step system), transparent disabled colour, the
            // toolbar padding, and `pressedOpacity: 1.0` with no fade —
            // so each button entity carries the `CupertinoButton` widget
            // plus its state, mirroring `CupertinoButton::spawn`, while
            // the toolbar keeps owning press paint and activation.
            let mut toolbar_button_widget = CupertinoButton::new(action.label())
                .size(CupertinoButtonSize::Small)
                .pressed_opacity(None);
            toolbar_button_widget.padding = UiRect::axes(
                Val::Px(self.button_padding_x_dp),
                Val::Px(self.button_padding_y_dp),
            );
            toolbar_button_widget.disabled_color = CupertinoColors::TRANSPARENT;
            toolbar_button_widget.minimum_size = Some((44.0, 44.0));
            let button = commands
                .spawn((
                    Button,
                    toolbar_button_widget,
                    CupertinoButtonState::default(),
                    button_semantics(Some(action.label()), false),
                    Node {
                        height: Val::Percent(100.0),
                        min_width: Val::Px(44.0),
                        // Flutter `_kToolbarButtonPadding` (C63): the
                        // vertical 18 dp padding is what makes the button
                        // (and therefore the bar) tall, not a fixed height.
                        padding: UiRect::axes(
                            Val::Px(self.button_padding_x_dp),
                            Val::Px(self.button_padding_y_dp),
                        ),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    CupertinoTextSelectionToolbarButton { toolbar, action },
                    CupertinoTextSelectionToolbarButtonState::default(),
                    ChildOf(bar),
                ))
                .id();
            // `Button` activation only: `ButtonPlugin` raises `Activate`
            // for pointer clicks and keyboard activation alike, so a
            // separate pointer-click observer would apply every action
            // twice. The press observers only track the pressed paint
            // state (C63) and never activate.
            commands
                .entity(button)
                .observe(on_toolbar_button_activate)
                .observe(on_toolbar_button_press)
                .observe(on_toolbar_button_release)
                .observe(on_toolbar_button_cancel)
                .observe(on_toolbar_button_out);
            // `_kToolbarButtonFontStyle` (`text_selection_toolbar_button.dart:17-22`):
            // bespoke size/tracking (-0.15), regular weight.
            let toolbar_style = crate::foundations::theme::CupertinoTextStyle::new(
                TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP,
                400,
                TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP,
            )
            .with_inherit(false);
            let label = spawn_text_node(
                commands,
                button,
                action.label(),
                &toolbar_style,
                TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP,
                Node::default(),
            );
            // Insert the resolved colour at spawn as well as the binding:
            // the toolbar root carries `UiOpacity`, whose propagation would
            // otherwise capture `Text`'s default white `TextColor` as the
            // base colour and keep the labels white-on-white.
            commands.entity(label).insert((
                CupertinoTextSelectionToolbarButtonLabel { action, button },
                // WP-3: the toolbar button is a `Small` CupertinoButton
                // (15 pt at scale 1.0, matching
                // `TEXT_SELECTION_TOOLBAR_FONT_SIZE_DP`), so its label
                // rides the button live-scale sync like any button
                // label instead of the former fade-system resize.
                CupertinoButtonLabel {
                    size: CupertinoButtonSize::Small,
                },
                CupertinoTextColor(TEXT_SELECTION_TOOLBAR_TEXT_COLOR),
                TextColor(theme.resolved_color(&TEXT_SELECTION_TOOLBAR_TEXT_COLOR)),
            ));
        }

        toolbar
    }
}

/// Resolves the controller state entity a focused entity belongs to:
/// the entity itself in headless mode, or its owning root when focus
/// sits on the native value entity (WP-11/A-03).
fn focused_owner(focused: Entity, natives: &Query<&CupertinoNativeTextInput>) -> Entity {
    natives.get(focused).map_or(focused, |mirror| mirror.owner)
}

/// Applies a toolbar action to the focused text field, then emits the
/// group-local event.
///
/// The toolbar carries no field link of its own, so the action targets the
/// entity holding `InputFocus` (resolved to its owner when focus sits
/// on the native value entity, WP-11/A-03) — the same field the keyboard
/// shortcuts in `super::keyboard` edit, through the same helpers.
///
/// In native mode the helpers write the controller state and the push
/// phase forwards the result into the native buffer (the WP-11
/// toolbar-on-native-selection interface; a full selection-gesture
/// layer is WP-19's).
///
/// Cut copies the raw selection to the clipboard and deletes it, Copy
/// keeps the selection, Paste inserts the clipboard contents over the
/// selection, and Select All selects the whole value.
///
/// Secure fields are never offered Copy/Cut: the action is suppressed
/// entirely (no clipboard write, no state change, and no selection-action
/// event) rather than firing a no-op event.
///
/// Clipboard access is optional: without a `Clipboard` resource the state
/// edits and the [`CupertinoTextSelectionAction`] event still happen, and
/// a failed clipboard write logs a warning and keeps the selection on
/// Cut. With no focused field only the event is emitted, preserving the
/// original event-only behaviour for standalone toolbars.
fn apply_toolbar_action(
    action: CupertinoTextSelectionActionKind,
    toolbar: Entity,
    mut fields: Query<&mut CupertinoTextFieldState>,
    natives: &Query<&CupertinoNativeTextInput>,
    focus: Option<&InputFocus>,
    clipboard: Option<&mut Clipboard>,
    commands: &mut Commands,
    now_ms: u64,
) {
    if let Some(focused_entity) = focus.and_then(InputFocus::get)
        && let Ok(mut state) = fields.get_mut(focused_owner(focused_entity, natives))
    {
        let focused = focused_owner(focused_entity, natives);
        if state.secure
            && matches!(
                action,
                CupertinoTextSelectionActionKind::Cut | CupertinoTextSelectionActionKind::Copy
            )
        {
            return;
        }
        let changed = match action {
            CupertinoTextSelectionActionKind::Cut => {
                cut_selection_to_clipboard(&mut state, focused, clipboard)
            }
            CupertinoTextSelectionActionKind::Copy => {
                copy_selection_to_clipboard(&state, clipboard);
                None
            }
            CupertinoTextSelectionActionKind::Paste => {
                paste_clipboard_into_field(&mut state, focused, clipboard, commands, now_ms)
            }
            CupertinoTextSelectionActionKind::SelectAll => {
                select_all_text(&mut state);
                None
            }
            CupertinoTextSelectionActionKind::Undo => state.undo(focused),
            CupertinoTextSelectionActionKind::Redo => state.redo(focused),
        };
        if let Some(changed) = changed {
            commands.trigger(changed);
        }
    }
    commands.trigger(CupertinoTextSelectionAction {
        entity: toolbar,
        action,
    });
}

/// Keeps the focus in the text field when the pointer presses a toolbar.
///
/// The actions apply to the focused field, and a field without the focus
/// closes its toolbar. For the same reason, the buttons have no `TabIndex`.
pub(super) fn keep_field_focus(mut request: On<AcquireFocus>) {
    request.propagate(false);
}

/// Emits the group-local action event when a toolbar button is activated.
pub(super) fn on_toolbar_button_activate(
    activate: On<Activate>,
    buttons: Query<&CupertinoTextSelectionToolbarButton>,
    fields: Query<&mut CupertinoTextFieldState>,
    natives: Query<&CupertinoNativeTextInput>,
    focus: Option<Res<InputFocus>>,
    time: Option<Res<Time>>,

    mut clipboard: Option<ResMut<Clipboard>>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let (toolbar, action) = (button.toolbar, button.action);
    apply_toolbar_action(
        action,
        toolbar,
        fields,
        &natives,
        focus.as_deref(),
        clipboard.as_deref_mut(),
        &mut commands,
        edit_now_ms(time.as_deref()),
    );
}

/// Marks a toolbar button pressed on a primary press (paint only, C63).
pub(super) fn on_toolbar_button_press(
    press: On<PointerPress>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut state) = buttons.get_mut(press.entity) {
        state.pressed = true;
    }
}

/// Clears the pressed paint on release (paint only, C63).
pub(super) fn on_toolbar_button_release(
    release: On<PointerRelease>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if release.button != PointerButton::Primary {
        return;
    }
    if let Ok(mut state) = buttons.get_mut(release.entity) {
        state.pressed = false;
    }
}

/// Clears the pressed paint on pointer cancellation (paint only, C63).
pub(super) fn on_toolbar_button_cancel(
    cancel: On<PointerCancel>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if let Ok(mut state) = buttons.get_mut(cancel.entity) {
        state.pressed = false;
    }
}

/// Clears the pressed paint when the pointer leaves (paint only, C63).
pub(super) fn on_toolbar_button_out(
    out: On<PointerOut>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if let Ok(mut state) = buttons.get_mut(out.entity) {
        state.pressed = false;
    }
}

/// Localized toolbar word for `action` (WP-13).
fn toolbar_action_label(
    localizations: &CupertinoLocalizations,
    action: CupertinoTextSelectionActionKind,
) -> &str {
    match action {
        CupertinoTextSelectionActionKind::Cut => &localizations.toolbar_cut_label,
        CupertinoTextSelectionActionKind::Copy => &localizations.toolbar_copy_label,
        CupertinoTextSelectionActionKind::Paste => &localizations.toolbar_paste_label,
        CupertinoTextSelectionActionKind::SelectAll => &localizations.toolbar_select_all_label,
        CupertinoTextSelectionActionKind::Undo => &localizations.toolbar_undo_label,
        CupertinoTextSelectionActionKind::Redo => &localizations.toolbar_redo_label,
    }
}

/// Whether `action` is disabled for a focused `field` (Flutter's
/// toolbar-button enablement: secure fields lose Cut/Copy, read-only
/// fields lose Cut/Paste/Undo/Redo, disabled fields lose everything).
///
/// Found-text-input WP-3/T24: the per-action gate is the central
/// foundation selection policy ([`CupertinoTextSelectionActionKind::allowed_by`]
/// over the field's flags) instead of a second hand-derived matrix —
/// notably a read-only secure field also loses Select All, which the
/// former branch list missed.
///
/// The `disabled` override stays on top because Cupertino disabled fields
/// receive no interaction at all, while the flag-level policy
/// deliberately still allows copying a disabled field's selection.
const fn toolbar_action_disabled(
    field: &CupertinoTextFieldState,
    action: CupertinoTextSelectionActionKind,
) -> bool {
    field.disabled || !action.allowed_by(field.selection_policy())
}

/// Advances caret blink phases and paints caret opacity/visibility.
///
/// Runs after
/// [`crate::components::text_inputs::sync_text_field_visuals_system`] so
/// the focused flag it maintains (including the phase reset on focus
/// gain) is already applied.
///
/// The caret's absolute position in its stack (and the single-line scroll
/// offset that keeps it visible) is owned by
/// `super::text_field_scroll::sync_text_field_caret_scroll_system`, which
/// runs right after this pass; this system paints only blink, size,
/// radius, and colour.
pub fn step_text_field_carets_system(
    time: Option<Res<Time>>,
    theme: Res<CupertinoThemeData>,
    motion: Option<Res<UiMotionConfig>>,
    mut fields: Query<&mut CupertinoTextFieldState>,
    mut carets: Query<
        (
            Entity,
            &CupertinoTextFieldCaret,
            &mut UiOpacity,
            &mut Node,
            &mut BackgroundColor,
            DimmedColors,
        ),
        Without<CupertinoTextFieldClearButton>,
    >,
    values: Query<
        (
            &CupertinoTextFieldValueText,
            Option<&TextLayoutInfo>,
            Option<&ComputedTextBlock>,
            Option<&ComputedNode>,
        ),
        Without<CupertinoTextFieldClearButton>,
    >,
) {
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let reduced_motion = reduced_motion(Some(&theme), motion.as_deref());
    for mut state in &mut fields {
        // Read the blink preconditions through an immutable borrow first:
        // calling the `&mut self` stepper on an idle field would mark the
        // component changed every frame and re-run the visual/text layout
        // passes with no actual state change.
        let should_step = {
            let state: &CupertinoTextFieldState = &state;
            state.focused
                && !state.disabled
                && state.show_cursor_effective()
                && !reduced_motion
                && state.cursor_opacity_animates
                && dt.is_finite()
                && dt > 0.0
        };
        if should_step {
            let _ = state.advance_caret(dt, reduced_motion);
        }
    }
    let mut line_heights: Vec<(Entity, Option<f32>)> = Vec::new();
    for (value_marker, layout, block, computed) in &values {
        if let (Some(layout), Some(computed)) = (layout, computed)
            && let Ok(state) = fields.get(value_marker.owner)
        {
            line_heights.push((
                value_marker.owner,
                line_height_dp_for_value(state, block, layout, computed.inverse_scale_factor),
            ));
        }
    }
    for (_entity, caret, mut opacity, mut node, mut background, dimmed) in &mut carets {
        let Ok(state) = fields.get(caret.owner) else {
            continue;
        };
        let expected_opacity = state.caret_opacity(reduced_motion);
        if (opacity.0 - expected_opacity).abs() > f32::EPSILON {
            opacity.0 = expected_opacity;
        }
        let expected_display = if state.focused && !state.disabled && state.show_cursor_effective()
        {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != expected_display {
            node.display = expected_display;
        }
        // Caret geometry/colour from the state (C58), with the height
        // derived from the laid-out line height when no explicit height
        // is set.
        let line_height = line_heights
            .iter()
            .find(|(owner, _)| *owner == caret.owner)
            .and_then(|(_, line)| *line);
        let fallback_height =
            theme.scaled_style_size(&theme.text_theme.text) * TEXT_FIELD_LINE_HEIGHT_FACTOR;
        // iOS prototype height: explicit or laid-out line height
        // plus the 2 dp bonus (see the caret-scroll pass, which
        // owns the same value from its snapshot).
        let expected_height = Val::Px(
            state
                .cursor_height_dp
                .unwrap_or_else(|| line_height.unwrap_or(fallback_height))
                .max(0.0)
                .mul_add(1.0, CARET_HEIGHT_BONUS_DP),
        );
        if node.height != expected_height {
            node.height = expected_height;
        }
        let expected_width = Val::Px(positive_or(state.cursor_width_dp, CARET_WIDTH_DP));
        if node.width != expected_width {
            node.width = expected_width;
        }
        let expected_radius = BorderRadius::all(Val::Px(state.cursor_radius_dp.max(0.0)));
        if node.border_radius != expected_radius {
            node.border_radius = expected_radius;
        }
        let expected_color = state.cursor_color.map_or_else(
            || theme.resolved_primary_color(),
            |color| theme.resolved_color(&color),
        );
        if !dimmed.shows_background(&background, expected_color) {
            background.0 = expected_color;
        }
    }
}

/// Advances selection-toolbar show transitions (125 ms fade, no scale)
/// and mirrors them into opacity and scale, then paints button
/// pressed/disabled states (C63) and divider hairlines.
///
/// Disabled-ness derives from the focused field (see
/// `toolbar_action_disabled`); with no focused field every button is
/// enabled, preserving the standalone event-only toolbar. Divider
/// widths follow the C50 hairline from the node's own computed inverse
/// scale factor once layout has published it.
///
/// Button paint splits by the toolbar root's form factor
/// (WP-23-11/CUP-08): mobile buttons paint the pressed colour while
/// pressed, desktop buttons paint the theme primary while hovered (and
/// the contrasting colour on their labels) and leave the press fade to
/// the button widget's `pressedOpacity` — neither paints while disabled.
#[allow(
    private_interfaces,
    reason = "the label marker type is a module-private detail of this registered system"
)]
pub fn step_text_selection_toolbars_system(
    time: Option<Res<Time>>,
    theme: Res<CupertinoThemeData>,
    localization_inputs: CupertinoLocalizationInputs,
    motion: Option<Res<UiMotionConfig>>,
    focus: Option<Res<InputFocus>>,
    natives: Query<&CupertinoNativeTextInput>,
    fields: Query<&CupertinoTextFieldState>,
    mut toolbars: Query<(
        &mut CupertinoTextSelectionToolbarState,
        &mut UiOpacity,
        &mut UiTransform,
    )>,
    forms: Query<(Entity, &CupertinoTextSelectionFormFactor)>,
    mut buttons: Query<
        (
            Entity,
            &CupertinoTextSelectionToolbarButton,
            &mut CupertinoTextSelectionToolbarButtonState,
            &mut BackgroundColor,
        ),
        Without<CupertinoTextSelectionToolbarDivider>,
    >,
    mut labels: Query<
        (
            Entity,
            &CupertinoTextSelectionToolbarButtonLabel,
            &mut Text,
            &mut TextColor,
            &mut CupertinoTextColor,
        ),
        Without<CupertinoTextSelectionToolbarButton>,
    >,
    mut dividers: Query<
        (
            &CupertinoTextSelectionToolbarDivider,
            &mut Node,
            Option<&ComputedNode>,
        ),
        Without<CupertinoTextSelectionToolbarButton>,
    >,
) {
    let dt = time.as_deref().map_or_default(Time::delta_secs);
    let reduced_motion = reduced_motion(Some(&theme), motion.as_deref());
    for (mut state, mut opacity, mut transform) in &mut toolbars {
        let _ = state.advance(dt, reduced_motion);
        if (opacity.0 - state.opacity()).abs() > f32::EPSILON {
            opacity.0 = state.opacity();
        }
        let scale = bevy::math::Vec2::splat(state.scale());
        if transform.scale != scale {
            transform.scale = scale;
        }
    }

    let focused_field = focus
        .as_deref()
        .and_then(InputFocus::get)
        .map(|entity| focused_owner(entity, &natives))
        .and_then(|entity| fields.get(entity).ok());
    let pressed_color = theme.resolved_color(&TEXT_SELECTION_TOOLBAR_PRESSED_COLOR);
    let primary_color = theme.resolved_primary_color();
    // Hover facts keyed by button entity, carried into the label
    // pass below (desktop labels turn contrasting under hover).
    let mut hovered_buttons: Vec<(Entity, bool)> = Vec::new();
    for (entity, button, mut state, mut background) in &mut buttons {
        let disabled =
            focused_field.is_some_and(|field| toolbar_action_disabled(field, button.action));
        if state.disabled != disabled {
            state.disabled = disabled;
        }
        hovered_buttons.push((entity, state.hovered && !disabled));
        let desktop = forms
            .get(button.toolbar)
            .is_ok_and(|(_, form)| form.is_desktop());
        let expected = if disabled {
            Color::NONE
        } else if desktop {
            // WP-23-11/CUP-08: the desktop button's hover fill is
            // the theme primary; its press fade is the widget's
            // `pressedOpacity` (0.7), not a painted colour.
            if state.hovered {
                primary_color
            } else {
                Color::NONE
            }
        } else if state.pressed {
            pressed_color
        } else {
            Color::NONE
        };
        if background.0 != expected {
            background.0 = expected;
        }
    }
    for (label_entity, label, mut text, mut color, mut binding) in &mut labels {
        // WP-13/CUP-F09: button words follow the effective (scope-aware)
        // localizations; the default resource's values are byte-identical
        // to the enum's English labels.
        let loc = localization_inputs.resolve(label_entity);
        let desired_label = toolbar_action_label(loc, label.action);
        if text.0 != desired_label {
            desired_label.clone_into(&mut text.0);
        }
        let disabled =
            focused_field.is_some_and(|field| toolbar_action_disabled(field, label.action));
        // WP-23-11/CUP-08: a hovered desktop button's label turns
        // the primary contrasting colour (Flutter paints
        // `primaryContrastingColor` on the hovered desktop button).
        // The binding stays untouched while hovered so the normal
        // colour restores itself on hover exit.
        let hovered = hovered_buttons
            .iter()
            .find(|(entity, _)| *entity == label.button)
            .is_some_and(|(_, hovered)| *hovered);
        if hovered {
            let expected_color = theme.resolved_primary_contrasting_color();
            if color.0 != expected_color {
                color.0 = expected_color;
            }
            continue;
        }
        let expected_binding = if disabled {
            CupertinoColors::INACTIVE_GRAY
        } else {
            TEXT_SELECTION_TOOLBAR_TEXT_COLOR
        };
        if binding.0 != expected_binding {
            binding.0 = expected_binding;
        }
        let expected_color = theme.resolved_color(&expected_binding);
        if color.0 != expected_color {
            color.0 = expected_color;
        }
    }
    for (_divider, mut node, computed) in &mut dividers {
        let inverse = computed.map_or(1.0, |computed| computed.inverse_scale_factor);
        let expected = Val::Px(hairline_width_dp(inverse));
        if node.width != expected {
            node.width = expected;
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::math::{Rect, Vec2};
    use bevy_ui_foundation::TextSelectionPolicy;

    use super::{CupertinoTextSelectionActionKind, CupertinoTextSelectionToolbar};

    // Found-text-input WP-3/T24 (Flutter `editable_text.dart:965-981`,
    // default `ToolbarOptions`): filtering drops refused actions and
    // preserves toolbar order; Undo/Redo follow the paste gate.
    #[test]
    fn retaining_allowed_with_filters_by_the_central_policy() {
        let actions = |policy: TextSelectionPolicy, extra: &[CupertinoTextSelectionActionKind]| {
            let mut toolbar =
                CupertinoTextSelectionToolbar::new(Rect::from_corners(Vec2::ZERO, Vec2::ZERO));
            for action in extra {
                toolbar = toolbar.action(*action);
            }
            toolbar.retaining_allowed_with(policy).actions
        };

        // Read-only plain: Cut/Paste/Undo/Redo refused, Copy/SelectAll kept.
        assert_eq!(
            actions(
                TextSelectionPolicy::new(false, true, false),
                &[
                    CupertinoTextSelectionActionKind::Undo,
                    CupertinoTextSelectionActionKind::Redo
                ]
            ),
            [
                CupertinoTextSelectionActionKind::Copy,
                CupertinoTextSelectionActionKind::SelectAll
            ]
        );
        // Secure writable: Copy/Cut refused, Paste/SelectAll/Undo/Redo kept.
        assert_eq!(
            actions(
                TextSelectionPolicy::new(true, false, false),
                &[
                    CupertinoTextSelectionActionKind::Undo,
                    CupertinoTextSelectionActionKind::Redo
                ]
            ),
            [
                CupertinoTextSelectionActionKind::Paste,
                CupertinoTextSelectionActionKind::SelectAll,
                CupertinoTextSelectionActionKind::Undo,
                CupertinoTextSelectionActionKind::Redo
            ]
        );
        // Read-only secure: the toolbar is empty.
        assert_eq!(
            actions(TextSelectionPolicy::new(true, true, false), &[]),
            Vec::<CupertinoTextSelectionActionKind>::new()
        );
    }
}

//! Selection-toolbar lifecycle and the desktop toolbar variant
//! (WP-23-11/CUP-07+CUP-08).
//!
//! Flutter's `EditableText` shows its context toolbar from the
//! selection overlay: the default `contextMenuBuilder`
//! (`cupertino/text_field.dart:818-826`) builds the adaptive
//! toolbar, which picks the mobile bar on iOS/Android/Fuchsia and
//! the desktop menu on Linux/macOS/Windows
//! (`cupertino/adaptive_text_selection_toolbar.dart:198-212`), and
//! the overlay retires it when the selection collapses, focus is
//! lost, or the toolbar is dismissed (`hideToolbar`,
//! `widgets/editable_text.dart:2829,2931,5715-5717`). Until this
//! pass the crate's toolbar was only the manual builder in
//! `super::toolbar`: pointer selection never spawned it and
//! nothing retired it.
//!
//! [`sync_text_selection_toolbar_lifecycle_system`] closes that
//! loop on the foundation portal basis (no new overlay engine):
//! while a focused mobile field holds a live selection whose policy
//! retains at least one action ([`cupertino_text_selection_toolbar_should_show`]),
//! or after a secondary press on a desktop field, the pass spawns
//! (once) the toolbar for that owner — the existing mobile builder,
//! or [`CupertinoDesktopTextSelectionToolbar`] on desktop fields —
//! under the field's parent, marked
//! [`CupertinoTextSelectionToolbarAuto`] and carrying an
//! [`OverlayPortal`] anchored to the owner with Escape dismissal.
//! The authored anchor geometry stays the builders' own (the
//! mobile bar's screen-padded anchor math is preserved verbatim),
//! re-derived from the owner's laid-out rect every frame so the
//! bar follows its field; the portal owns open/close display and
//! Escape, exactly like the foundation `SelectableText` toolbar.
//! When the selection collapses, the field loses focus, is
//! disabled, or the portal is Escape-closed, the pass retires the
//! auto toolbar (despawn) — an Escape dismissal additionally
//! latches the dismissed range on the owner so the same selection
//! does not immediately resurrect it. Manual toolbars spawned
//! through the builders directly carry no auto marker and are
//! never touched by the pass.
//!
//! The desktop menu follows Flutter on macOS
//! (`widgets/text_selection.dart`, `onSecondaryTap`): a selection
//! alone never opens it, a secondary press opens it at the pointer,
//! and a primary press, an action, a change of the text or the
//! selection, Escape, and the loss of focus close it.
//!
//! The form factor is host opt-in state
//! ([`CupertinoTextFieldState::selection_form_factor`]), never
//! auto-detected — the foundation's platform policy
//! (`super::text_field_magnifier`, lines 34-41). Desktop fields
//! get the vertical 222 dp menu (`desktop_text_selection_toolbar.dart:19-45`),
//! zero-size handles (gated in
//! [`CupertinoTextFieldState::should_show_selection_handles`]),
//! and no magnifier (gated in
//! [`CupertinoTextFieldState::magnifier_effectively_enabled`]),
//! mirroring Flutter's platform switch
//! (`cupertino/text_field.dart:1453-1471`).

use super::toolbar::{
    CupertinoTextSelectionToolbarButtonLabel, keep_field_focus, on_toolbar_button_activate,
    on_toolbar_button_cancel, on_toolbar_button_out, on_toolbar_button_press,
    on_toolbar_button_release,
};
use super::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ChildOf, Color, Commands, Component,
    CupertinoColors, CupertinoSearchTextField, CupertinoTextColor, CupertinoTextField,
    CupertinoTextFieldState, CupertinoTextSelectionAction, CupertinoTextSelectionActionKind,
    CupertinoTextSelectionToolbar, CupertinoTextSelectionToolbarButton,
    CupertinoTextSelectionToolbarButtonState, CupertinoTextSelectionToolbarRoot,
    CupertinoTextSelectionToolbarState, CupertinoThemeData, Entity, FlexDirection, JustifyContent,
    Node, On, PositionType, Query, Res, TEXT_FIELD_LINE_HEIGHT_FACTOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR, TEXT_SELECTION_DESKTOP_TOOLBAR_BLUR_SIGMA,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY,
    TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP,
    TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_SATURATION_BOOST,
    TEXT_SELECTION_DESKTOP_TOOLBAR_SCREEN_PADDING_DP, TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR,
    TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP, TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP,
    TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP, TEXT_SELECTION_TOOLBAR_TEXT_COLOR, TextColor,
    UiOpacity, UiRect, UiTransform, Val, spawn_text_node,
};
use crate::components::actions::{
    CupertinoButton, CupertinoButtonAlignment, CupertinoButtonState, button_semantics,
};
use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::Local;
use bevy::math::{Rect, Vec2};
use bevy::picking::events::PointerOver;
use bevy::ui::{
    BoxShadow, ComputedNode, GlobalZIndex, Overflow, OverrideClip, ShadowStyle, UiGlobalTransform,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::numeric::{finite_or, positive_or};
use bevy_ui_foundation::{
    OverlayPortal, SELECTION_TOOLBAR_Z_INDEX, TextSelectionPolicy, UiBackdropFilter,
};

/// Which selection chrome a field (or a spawned toolbar) presents.
///
/// WP-23-11/CUP-08: Flutter's platform switch in
/// `cupertino/adaptive_text_selection_toolbar.dart:198-212` —
/// mobile bar on Android/iOS/Fuchsia, desktop menu on
/// Linux/macOS/Windows. The crate never reads the host OS; hosts
/// opt in per field through
/// `CupertinoTextField::selection_form_factor` (default mobile).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoTextSelectionFormFactor {
    /// iOS-style horizontal action bar with teardrop handles and
    /// the magnifier loupe (Flutter's mobile branch).
    #[default]
    Mobile,
    /// macOS-style vertical 222 dp menu, opened by a secondary press,
    /// with zero-size handles and no magnifier (Flutter's desktop branch,
    /// `cupertino/desktop_text_selection_toolbar.dart:19-45`).
    Desktop,
}

impl CupertinoTextSelectionFormFactor {
    /// Returns `true` for the desktop variant.
    #[must_use]
    pub const fn is_desktop(self) -> bool {
        matches!(self, Self::Desktop)
    }

    /// Returns `true` for the mobile variant.
    #[must_use]
    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Mobile)
    }
}

/// Marks a toolbar root as lifecycle-owned by
/// [`sync_text_selection_toolbar_lifecycle_system`] for `owner`
/// (WP-23-11/CUP-07). Only auto-spawned toolbars carry it; the
/// pass retires exactly these entities.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarAuto {
    /// Owning text field root the toolbar is anchored to.
    pub owner: Entity,
    /// Form factor the toolbar was spawned with; a runtime flip of
    /// the field's factor retires and respawns it.
    pub form_factor: CupertinoTextSelectionFormFactor,
}

/// Latch left on a field root when its auto toolbar was retired by
/// an Escape dismissal.
///
/// WP-23-11/CUP-07: the same selection range must not resurrect
/// the toolbar (Flutter's `hideToolbar` holds until the next
/// explicit show). The lifecycle pass clears the latch as soon
/// as the selection range changes or collapses.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextSelectionToolbarDismissed {
    /// Selection range (`(start, end)` graphemes) that was
    /// dismissed.
    pub range: (usize, usize),
}

/// The open menu of a desktop field.
///
/// A secondary press on the field inserts it. The lifecycle pass shows the
/// menu while it exists and removes it when the field changes.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoDesktopTextSelectionMenuOpen {
    /// Position of the press in the window, in logical pixels of the UI.
    position: Vec2,
    /// Caret, selection, and length of the text at the press.
    content: (usize, Option<(usize, usize)>, usize),
}

impl CupertinoDesktopTextSelectionMenuOpen {
    /// Opens the menu of the field with `state` at `position`.
    pub(super) fn new(position: Vec2, state: &CupertinoTextFieldState) -> Self {
        Self {
            position,
            content: Self::content(state),
        }
    }

    fn content(state: &CupertinoTextFieldState) -> (usize, Option<(usize, usize)>, usize) {
        (state.cursor, state.selection_range(), state.grapheme_len())
    }

    /// Whether the menu still belongs to the field with `state`.
    fn is_current(&self, state: &CupertinoTextFieldState) -> bool {
        state.selection_form_factor.is_desktop()
            && state.focused
            && !state.disabled
            && self.content == Self::content(state)
    }
}

/// The actions an auto toolbar offers for `state`: what the policy allows,
/// Cut and Copy only with a selection, and Select All only with a text.
fn auto_toolbar_actions(state: &CupertinoTextFieldState) -> Vec<CupertinoTextSelectionActionKind> {
    let policy = state.selection_policy();
    CupertinoTextSelectionActionKind::ALL
        .into_iter()
        .filter(|action| action.allowed_by(policy))
        .filter(|action| match action {
            CupertinoTextSelectionActionKind::Cut | CupertinoTextSelectionActionKind::Copy => {
                state.has_selection()
            }
            CupertinoTextSelectionActionKind::SelectAll => state.has_text(),
            _ => true,
        })
        .collect()
}

/// Whether the selection of `state` alone shows the auto toolbar
/// right now (WP-23-11/CUP-07).
///
/// The field must be focused and enabled with a live
/// (non-collapsed) selection the policy allows selecting, and at
/// least one default action must survive the policy filter — an
/// empty action list builds nothing, mirroring the adaptive
/// toolbar's empty-children shrink
/// (`cupertino/adaptive_text_selection_toolbar.dart:212-216`).
/// The selection must not come from the keyboard (the same cause
/// gate as the selection handles,
/// `cupertino/text_field.dart:1198-1224`).
///
/// Always `false` for desktop fields: their menu opens with a
/// secondary press only (`widgets/text_selection.dart`,
/// `onSecondaryTap`).
#[must_use]
pub fn cupertino_text_selection_toolbar_should_show(state: &CupertinoTextFieldState) -> bool {
    if !state.focused || state.disabled || !state.has_selection() || !state.can_select() {
        return false;
    }
    if state.selection_form_factor.is_desktop() || state.selection_from_keyboard {
        return false;
    }
    !auto_toolbar_actions(state).is_empty()
}

/// The 4x5 saturation colour matrix for a backdrop saturation boost.
///
/// WP-23-11/CUP-08, ported from `_matrixWithSaturation`
/// (`cupertino/desktop_text_selection_toolbar.dart:66-80`): each
/// row is `luma_i * (1 - s)` with `s` added on the diagonal channel.
/// A non-finite boost reads as `1.0` (identity).
#[must_use]
pub fn cupertino_desktop_toolbar_saturation_matrix(saturation: f32) -> [f32; 20] {
    let saturation = finite_or(saturation, 1.0);
    let r = 0.213 * (1.0 - saturation);
    let g = 0.715 * (1.0 - saturation);
    let b = 0.072 * (1.0 - saturation);
    [
        r + saturation,
        g,
        b,
        0.0,
        0.0, //
        r,
        g + saturation,
        b,
        0.0,
        0.0, //
        r,
        g,
        b + saturation,
        0.0,
        0.0, //
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

/// Top-left origin of the desktop toolbar for `anchor`.
///
/// WP-23-11/CUP-08: Flutter's
/// `DesktopTextSelectionToolbarLayoutDelegate.getPositionForChild`
/// (`widgets/desktop_text_selection_toolbar_layout_delegate.dart:28-39`)
/// — the anchor wins unless the child overhangs the bounds, in
/// which case it shifts back by exactly the overhang. A
/// non-positive/non-finite bounds size (pre-layout hosts) leaves
/// the anchor untouched; non-finite anchor/child values sanitise
/// to `0`.
#[must_use]
pub fn cupertino_desktop_toolbar_origin(anchor: Vec2, child_size: Vec2, bounds_size: Vec2) -> Vec2 {
    let finite_or_zero = |value: f32| finite_or(value, 0.0);
    let anchor = Vec2::new(finite_or_zero(anchor.x), finite_or_zero(anchor.y));
    let child = Vec2::new(finite_or_zero(child_size.x), finite_or_zero(child_size.y));
    if !bounds_size.x.is_finite()
        || !bounds_size.y.is_finite()
        || bounds_size.x <= 0.0
        || bounds_size.y <= 0.0
    {
        return anchor;
    }
    let overhang = Vec2::new(
        anchor.x + child.x - bounds_size.x,
        anchor.y + child.y - bounds_size.y,
    );
    Vec2::new(
        if overhang.x > 0.0 {
            anchor.x - overhang.x
        } else {
            anchor.x
        },
        if overhang.y > 0.0 {
            anchor.y - overhang.y
        } else {
            anchor.y
        },
    )
}

/// Builder for the desktop (macOS-style) text selection toolbar.
///
/// WP-23-11/CUP-08: a vertical 222 dp menu
/// (`cupertino/desktop_text_selection_toolbar.dart:19-45`) with
/// 6 dp panel padding, an 8 dp corner radius, a 1 dp border, the
/// translucent `0xB2FFFFFF`/`0xB2303030` fill over a blur-20 /
/// saturation-3 backdrop spec, and the measured offset shadow.
/// Buttons are full-width left-aligned rows at 14 pt with
/// `8/2/8/5` padding and a 4 dp radius
/// (`cupertino/desktop_text_selection_toolbar_button.dart:15-22,93-99`).
#[derive(Debug, Clone)]
pub struct CupertinoDesktopTextSelectionToolbar {
    anchor: Vec2,
    actions: Vec<CupertinoTextSelectionActionKind>,
    screen_size: Option<Vec2>,
}

impl CupertinoDesktopTextSelectionToolbar {
    /// Creates a desktop toolbar anchored at `anchor` (the point
    /// its top-left tries to sit at) with all four actions.
    #[must_use]
    pub fn new(anchor: Vec2) -> Self {
        Self {
            anchor,
            actions: CupertinoTextSelectionActionKind::ALL.to_vec(),
            screen_size: None,
        }
    }

    /// Replaces the anchor point.
    #[must_use]
    pub const fn anchor(mut self, anchor: Vec2) -> Self {
        self.anchor = anchor;
        self
    }

    /// Replaces the action list, in menu order.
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

    /// Drops every action the central selection policy refuses
    /// for the field, preserving menu order (the desktop twin of
    /// the mobile builder's filter).
    #[must_use]
    pub fn retaining_allowed_with(mut self, policy: TextSelectionPolicy) -> Self {
        self.actions.retain(|action| action.allowed_by(policy));
        self
    }

    /// Provides the viewport size used to shift the menu back
    /// inside the 8 dp screen padding (`_kToolbarScreenPadding`,
    /// `cupertino/desktop_text_selection_toolbar.dart:19`) when it
    /// would overhang — Flutter's desktop layout delegate in the
    /// padded viewport.
    #[must_use]
    pub const fn screen_size(mut self, size: Vec2) -> Self {
        self.screen_size = Some(size);
        self
    }

    /// The height of one desktop menu row in logical pixels:
    /// `2 + 5` button padding plus the 14 pt label line at
    /// [`TEXT_FIELD_LINE_HEIGHT_FACTOR`] (`2 + 5 + 16.8 = 23.8`).
    #[must_use]
    pub const fn effective_button_height(&self) -> f32 {
        TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP.mul_add(
            TEXT_FIELD_LINE_HEIGHT_FACTOR,
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP
                + TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP,
        )
    }

    /// The full menu height in logical pixels: the panel padding
    /// on both ends plus one row per action.
    #[must_use]
    pub fn effective_height(&self) -> f32 {
        let rows = super::u32_to_f32(u32::try_from(self.actions.len()).unwrap_or(u32::MAX));
        rows.mul_add(
            self.effective_button_height(),
            2.0 * TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP,
        )
    }

    /// Top-left origin of the menu for its anchor: the desktop
    /// layout delegate's overhang shift
    /// ([`cupertino_desktop_toolbar_origin`]) inside the 8 dp
    /// padded viewport when a screen size is known.
    #[must_use]
    pub fn anchor_origin(&self) -> Vec2 {
        let child = Vec2::new(
            TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP,
            self.effective_height(),
        );
        let Some(size) = self.screen_size else {
            return cupertino_desktop_toolbar_origin(self.anchor, child, Vec2::ZERO);
        };
        if !size.x.is_finite() || !size.y.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
            return cupertino_desktop_toolbar_origin(self.anchor, child, Vec2::ZERO);
        }
        let pad = Vec2::splat(TEXT_SELECTION_DESKTOP_TOOLBAR_SCREEN_PADDING_DP);
        let bounds = Vec2::new(
            f32::mul_add(-2.0, pad.x, size.x).max(0.0),
            f32::mul_add(-2.0, pad.y, size.y).max(0.0),
        );
        let origin = cupertino_desktop_toolbar_origin(self.anchor - pad, child, bounds) + pad;
        // Keep the menu inside the padding when it fits at all
        // (the delegate can still leave it past the far edge when
        // the child is wider than the padded bounds).
        Vec2::new(
            origin.x.clamp(pad.x, (size.x - pad.x - child.x).max(pad.x)),
            origin.y.clamp(pad.y, (size.y - pad.y - child.y).max(pad.y)),
        )
    }

    /// Spawns the desktop menu under `parent` and returns its
    /// root entity. Buttons emit the same group-local
    /// `CupertinoTextSelectionAction` event and drive the same
    /// focused-field actions as the mobile bar (the shared
    /// observers in `super::toolbar`).
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the desktop menu subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let origin = self.anchor_origin();
        let background = theme.resolved_color(&TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR);
        let border = theme.resolved_color(&TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR);
        let root = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(origin.x),
                    top: Val::Px(origin.y),
                    width: Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                CupertinoTextSelectionToolbarRoot,
                CupertinoTextSelectionFormFactor::Desktop,
                CupertinoTextSelectionToolbarState::new(),
                UiOpacity(0.0),
                UiTransform::default(),
                ChildOf(parent),
            ))
            .observe(keep_field_focus)
            .id();
        let surface = commands
            .spawn((
                Node {
                    width: Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP),
                    padding: UiRect::all(Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP)),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(
                        TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP,
                    )),
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                BackgroundColor(background),
                BorderColor::all(border),
                // Flutter composes saturation (outer) over blur 20
                // under the translucent fill; bevy_ui has no
                // backdrop pass, so the exact spec is stamped for
                // a host pass (foundation backdrop contract).
                UiBackdropFilter::new(
                    TEXT_SELECTION_DESKTOP_TOOLBAR_BLUR_SIGMA,
                    cupertino_desktop_toolbar_saturation_matrix(
                        TEXT_SELECTION_DESKTOP_TOOLBAR_SATURATION_BOOST,
                    ),
                    true,
                ),
                BoxShadow(vec![ShadowStyle {
                    color: TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR,
                    x_offset: Val::Px(0.0),
                    y_offset: Val::Px(4.0),
                    spread_radius: Val::Px(0.5),
                    blur_radius: Val::Px(10.0),
                }]),
                ChildOf(root),
            ))
            .id();
        for action in &self.actions {
            let action = *action;
            let mut widget = CupertinoButton::new(action.label())
                .alignment(CupertinoButtonAlignment::CenterLeft)
                .pressed_opacity(Some(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY));
            widget.padding = UiRect::new(
                Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP),
                Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP),
                Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP),
                Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP),
            );
            widget.border_radius = TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP;
            widget.minimum_size = Some((0.0, 0.0));
            widget.disabled_color = CupertinoColors::TRANSPARENT;
            let button = commands
                .spawn((
                    Button,
                    widget,
                    CupertinoButtonState::default(),
                    button_semantics(Some(action.label()), false),
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::new(
                            Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP),
                            Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP),
                            Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP),
                            Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP),
                        ),
                        border_radius: BorderRadius::all(Val::Px(
                            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP,
                        )),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::FlexStart,
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                    CupertinoTextSelectionToolbarButton {
                        toolbar: root,
                        action,
                    },
                    CupertinoTextSelectionToolbarButtonState::default(),
                    ChildOf(surface),
                ))
                .id();
            commands
                .entity(button)
                .observe(on_toolbar_button_activate)
                .observe(on_toolbar_button_press)
                .observe(on_toolbar_button_release)
                .observe(on_toolbar_button_cancel)
                .observe(on_toolbar_button_out)
                .observe(on_desktop_toolbar_button_over)
                .observe(on_desktop_toolbar_button_out);
            // Desktop button tracking is the mobile value (-0.15,
            // `desktop_text_selection_toolbar_button.dart:15-19`).
            let toolbar_style = crate::foundations::theme::CupertinoTextStyle::new(
                TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP,
                400,
                TEXT_SELECTION_TOOLBAR_LETTER_SPACING_DP,
            )
            .with_inherit(false);
            let label = spawn_text_node(
                commands,
                button,
                action.label(),
                &toolbar_style,
                TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP,
                Node::default(),
            );
            commands.entity(label).insert((
                CupertinoTextSelectionToolbarButtonLabel { action, button },
                CupertinoTextColor(TEXT_SELECTION_TOOLBAR_TEXT_COLOR),
                TextColor(theme.resolved_color(&TEXT_SELECTION_TOOLBAR_TEXT_COLOR)),
            ));
        }
        root
    }
}

/// Stamps desktop button hover on pointer entry (paint only; the
/// toolbar step system mirrors it into the primary fill).
fn on_desktop_toolbar_button_over(
    over: On<PointerOver>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if over.pointer.id.is_touch() {
        return;
    }
    if let Ok(mut state) = buttons.get_mut(over.entity) {
        state.hovered = true;
    }
}

/// Clears desktop button hover on pointer exit.
fn on_desktop_toolbar_button_out(
    out: On<bevy::picking::events::PointerOut>,
    mut buttons: Query<&mut CupertinoTextSelectionToolbarButtonState>,
) {
    if let Ok(mut state) = buttons.get_mut(out.entity) {
        state.hovered = false;
    }
}

impl CupertinoTextField {
    /// Sets which selection chrome the field presents (WP-23-11/
    /// CUP-08): mobile (default) or the desktop vertical menu,
    /// which a secondary press opens at the pointer.
    /// Desktop also zeroes the selection handles and gates the
    /// magnifier off, mirroring Flutter's platform switch
    /// (`cupertino/text_field.dart:1453-1471`,
    /// `cupertino/adaptive_text_selection_toolbar.dart:198-212`).
    /// The crate never auto-detects the host platform, so desktop
    /// hosts opt in explicitly.
    #[must_use]
    pub const fn selection_form_factor(
        mut self,
        form_factor: CupertinoTextSelectionFormFactor,
    ) -> Self {
        self.state.selection_form_factor = form_factor;
        self
    }
}

impl CupertinoSearchTextField {
    /// Sets which selection chrome the search field presents
    /// (WP-23-11/CUP-08); see
    /// [`CupertinoTextField::selection_form_factor`].
    #[must_use]
    pub const fn selection_form_factor(
        mut self,
        form_factor: CupertinoTextSelectionFormFactor,
    ) -> Self {
        self.state.selection_form_factor = form_factor;
        self
    }
}

/// Logical rect of a laid-out node: centre from the global
/// transform, size from the computed node, both scaled by the
/// inverse scale factor (the foundation portal convention).
fn logical_rect(computed: &ComputedNode, transform: &UiGlobalTransform) -> Rect {
    let inverse = positive_or(computed.inverse_scale_factor, 1.0);
    Rect::from_center_size(transform.translation * inverse, computed.size() * inverse)
}

/// Where the toolbar of a field goes.
#[derive(Debug, Clone, Copy, Default)]
struct ToolbarSpace {
    /// Rect of the field in the root of its UI tree, zero before the first
    /// layout.
    anchor: Rect,
    /// Size of the root: the screen for the clamps of the builders.
    bounds: Option<Vec2>,
    /// Origin of the parent of the field and the toolbar in the root.
    parent_origin: Vec2,
    /// Position of the desktop menu in the root.
    menu: Vec2,
}

impl ToolbarSpace {
    /// Whether the mobile bar is above the field: always, except if there
    /// is only enough space below it.
    fn mobile_bar_above(self) -> bool {
        let Some(bounds) = self.bounds else {
            return true;
        };
        let bar = CupertinoTextSelectionToolbar::new(self.anchor);
        if bar.anchor_origin().y >= TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP {
            return true;
        }
        let height = bar.effective_button_height();
        let below = bar.prefer_above(false).anchor_origin().y;
        below + height > bounds.y - TEXT_SELECTION_TOOLBAR_SCREEN_PADDING_DP
    }
}

/// Resolves the [`ToolbarSpace`] of `owner`, whose desktop menu is at `menu`
/// in the window.
fn toolbar_space(
    owner: Entity,
    menu: Vec2,
    parents: &Query<&ChildOf>,
    rects: &Query<(&ComputedNode, &UiGlobalTransform)>,
) -> ToolbarSpace {
    let rect_of = |entity: Entity| {
        let (computed, transform) = rects.get(entity).ok()?;
        Some(logical_rect(computed, transform))
    };
    let Some(owner_rect) = rect_of(owner) else {
        return ToolbarSpace {
            menu,
            ..ToolbarSpace::default()
        };
    };
    let parent = parents.get(owner).ok().map(ChildOf::parent);
    let Some(parent_rect) = parent.and_then(rect_of) else {
        return ToolbarSpace {
            anchor: owner_rect,
            menu,
            ..ToolbarSpace::default()
        };
    };
    let root_rect = rect_of(parents.root_ancestor(owner)).unwrap_or(parent_rect);
    ToolbarSpace {
        anchor: Rect::from_center_size(owner_rect.center() - root_rect.min, owner_rect.size()),
        bounds: Some(root_rect.size()),
        parent_origin: parent_rect.min - root_rect.min,
        menu: menu - root_rect.min,
    }
}

/// Per-field snapshot the lifecycle pass works from (collected
/// before any mutable writes).
struct FieldSnap {
    owner: Entity,
    form_factor: CupertinoTextSelectionFormFactor,
    range: Option<(usize, usize)>,
    desired: bool,
    /// Position of the open desktop menu in the window.
    menu: Vec2,
    /// Whether the desktop menu opened since the last pass.
    opened: bool,
}

/// Takes the snapshot of the field `owner` and removes an outdated `menu`.
fn field_snap(
    commands: &mut Commands,
    owner: Entity,
    state: &CupertinoTextFieldState,
    menu: Option<Ref<CupertinoDesktopTextSelectionMenuOpen>>,
) -> FieldSnap {
    let current = menu.as_ref().filter(|menu| menu.is_current(state));
    if menu.is_some() && current.is_none() {
        commands
            .entity(owner)
            .remove::<CupertinoDesktopTextSelectionMenuOpen>();
    }
    FieldSnap {
        owner,
        form_factor: state.selection_form_factor,
        range: state.selection_range(),
        desired: cupertino_text_selection_toolbar_should_show(state)
            || current.is_some() && !auto_toolbar_actions(state).is_empty(),
        menu: current.map_or(Vec2::ZERO, |menu| menu.position),
        opened: current.is_some_and(DetectChanges::is_changed),
    }
}

/// Authored origin of an auto toolbar for `form_factor` in the parent
/// of its field (the builders' own anchor math, reused for the
/// per-frame follow).
fn auto_toolbar_origin(
    form_factor: CupertinoTextSelectionFormFactor,
    actions: &[CupertinoTextSelectionActionKind],
    space: ToolbarSpace,
    above: bool,
) -> Vec2 {
    let ToolbarSpace { anchor, bounds, .. } = space;
    let origin = if form_factor.is_desktop() {
        let mut builder =
            CupertinoDesktopTextSelectionToolbar::new(space.menu).actions(actions.iter().copied());
        if let Some(bounds) = bounds {
            builder = builder.screen_size(bounds);
        }
        builder.anchor_origin()
    } else {
        let mut builder = CupertinoTextSelectionToolbar::new(anchor).prefer_above(above);
        if let Some(bounds) = bounds {
            builder = builder.screen_size(bounds);
        }
        builder.anchor_origin()
    };
    origin - space.parent_origin
}

/// Spawns the auto toolbar for one field under `parent` and marks it
/// lifecycle-owned with an Escape-dismissable portal. It is painted over
/// everything else and not clipped, like in Flutter's overlay.
fn spawn_auto_toolbar(
    commands: &mut Commands,
    parent: Entity,
    owner: Entity,
    theme: &CupertinoThemeData,
    state: &CupertinoTextFieldState,
    space: ToolbarSpace,
) -> Entity {
    let ToolbarSpace { anchor, bounds, .. } = space;
    let above = space.mobile_bar_above();
    let actions = auto_toolbar_actions(state);
    let form_factor = state.selection_form_factor;
    let toolbar = if form_factor.is_desktop() {
        let mut builder =
            CupertinoDesktopTextSelectionToolbar::new(space.menu).actions(actions.iter().copied());
        if let Some(bounds) = bounds {
            builder = builder.screen_size(bounds);
        }
        builder.spawn(commands, parent, theme)
    } else {
        // Mobile (and any future variant) takes the mobile bar.
        let mut builder = CupertinoTextSelectionToolbar::new(anchor)
            .prefer_above(above)
            .actions(actions.iter().copied());
        if let Some(bounds) = bounds {
            builder = builder.screen_size(bounds);
        }
        builder.spawn(commands, parent, theme)
    };
    commands.entity(toolbar).insert((
        CupertinoTextSelectionToolbarAuto { owner, form_factor },
        GlobalZIndex(SELECTION_TOOLBAR_Z_INDEX),
        OverrideClip,
        OverlayPortal {
            anchor: Some(owner),
            // Authored builder geometry owns placement (the mobile
            // bar's centring/screen clamps stay exact); the portal
            // carries the open/close/Escape contract.
            anchor_placement: None,
            dismiss_on_scrim: false,
            dismiss_on_escape: true,
            open: true,
            maintain_state: true,
        },
    ));
    if form_factor.is_desktop() {
        // Each action closes the menu, also one that changes nothing.
        commands.entity(toolbar).observe(
            move |_: On<CupertinoTextSelectionAction>, mut commands: Commands| {
                commands
                    .entity(owner)
                    .try_remove::<CupertinoDesktopTextSelectionMenuOpen>();
            },
        );
    }
    // The builder placed the toolbar in the root, but it is a child of the
    // parent of the field.
    let origin = auto_toolbar_origin(form_factor, &actions, space, above);
    commands
        .entity(toolbar)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.left = Val::Px(origin.x);
            node.top = Val::Px(origin.y);
        });
    toolbar
}

/// Lifecycle pass (WP-23-11/CUP-07).
///
/// Spawns each focused field's selection toolbar while its
/// selection is live (desktop fields: from a secondary press until
/// the field changes) and retires it on collapse, blur, disable,
/// form-factor flip, or Escape dismissal (latching the dismissal
/// per selection range of a mobile field). Runs after the visual sync (fresh focus
/// flags) and before the toolbar fade step, so a toolbar spawned
/// this frame already starts its 125 ms entrance. Manual
/// builder-spawned toolbars (no
/// [`CupertinoTextSelectionToolbarAuto`] marker) are never
/// retired here.
pub fn sync_text_selection_toolbar_lifecycle_system(
    theme: Res<CupertinoThemeData>,
    mut commands: Commands,
    fields: Query<(
        Entity,
        &CupertinoTextFieldState,
        Option<Ref<CupertinoDesktopTextSelectionMenuOpen>>,
    )>,
    parents: Query<&ChildOf>,
    dismissed: Query<(Entity, &CupertinoTextSelectionToolbarDismissed)>,
    mut autos: Query<(
        Entity,
        &CupertinoTextSelectionToolbarAuto,
        &mut Node,
        Option<&OverlayPortal>,
    )>,
    rects: Query<(&ComputedNode, &UiGlobalTransform)>,
    // Whether each auto toolbar was spawned above its field. The arrow of
    // the mobile bar depends on it, so a change respawns the bar.
    mut sides: Local<EntityHashMap<bool>>,
) {
    let field_snaps: Vec<FieldSnap> = fields
        .iter()
        .map(|(owner, state, menu)| field_snap(&mut commands, owner, state, menu))
        .collect();
    let dismissed_snapshot: Vec<(Entity, (usize, usize))> = dismissed
        .iter()
        .map(|(entity, marker)| (entity, marker.range))
        .collect();
    sides.retain(|toolbar, _| autos.contains(*toolbar));

    let mut surviving: Vec<Entity> = Vec::new();
    // Owners dismissed in this very pass: their latch insertion
    // is queued, so the spawn pass below must not resurrect them
    // from the (pre-dismissal) snapshot.
    let mut dismissed_now: Vec<Entity> = Vec::new();
    for (entity, auto, mut node, portal) in &mut autos {
        let Some(field) = field_snaps.iter().find(|field| field.owner == auto.owner) else {
            commands.entity(entity).despawn();
            continue;
        };
        if !field.desired || field.opened || field.form_factor != auto.form_factor {
            commands.entity(entity).despawn();
            continue;
        }
        if portal.is_some_and(|portal| !portal.open) {
            // Escape-dismissed through the portal contract: retire
            // and latch this exact range so it stays retired. The
            // desktop menu needs no latch, only a press opens it.
            commands.entity(entity).despawn();
            dismissed_now.push(auto.owner);
            if auto.form_factor.is_desktop() {
                commands
                    .entity(auto.owner)
                    .remove::<CupertinoDesktopTextSelectionMenuOpen>();
            } else if let Some(range) = field.range {
                commands
                    .entity(auto.owner)
                    .insert(CupertinoTextSelectionToolbarDismissed { range });
            }
            continue;
        }
        // Follow the field: re-derive the authored origin from
        // the owner's current rect (no-op pre-layout).
        let space = toolbar_space(auto.owner, field.menu, &parents, &rects);
        let above = space.mobile_bar_above();
        if auto.form_factor.is_mobile() && *sides.entry(entity).or_insert(above) != above {
            commands.entity(entity).despawn();
            continue;
        }
        surviving.push(auto.owner);
        if space.anchor != Rect::default() || space.bounds.is_some() {
            let actions = fields
                .get(auto.owner)
                .map_or_else(|_| Vec::new(), |(_, state, _)| auto_toolbar_actions(state));
            let origin = auto_toolbar_origin(auto.form_factor, &actions, space, above);
            let left = Val::Px(origin.x);
            let top = Val::Px(origin.y);
            if node.left != left {
                node.left = left;
            }
            if node.top != top {
                node.top = top;
            }
        }
    }

    // Clear stale dismissal latches (collapsed, changed range, or
    // the owner is gone is impossible — its components despawn
    // with it; a missing field snap just leaves nothing to do).
    for (owner, range) in &dismissed_snapshot {
        let stale = field_snaps
            .iter()
            .find(|field| field.owner == *owner)
            .is_none_or(|field| field.range != Some(*range));
        if stale {
            commands
                .entity(*owner)
                .remove::<CupertinoTextSelectionToolbarDismissed>();
        }
    }

    // Spawn for desired fields with no surviving toolbar (and no
    // live dismissal latch for the current range).
    for field in &field_snaps {
        if !field.desired
            || surviving.contains(&field.owner)
            || dismissed_now.contains(&field.owner)
        {
            continue;
        }
        if dismissed_snapshot
            .iter()
            .any(|(owner, range)| *owner == field.owner && field.range == Some(*range))
        {
            continue;
        }
        let Some((_, state, _)) = fields.get(field.owner).ok() else {
            continue;
        };
        let parent = parents
            .get(field.owner)
            .map_or(field.owner, ChildOf::parent);
        let space = toolbar_space(field.owner, field.menu, &parents, &rects);
        let toolbar = spawn_auto_toolbar(&mut commands, parent, field.owner, &theme, state, space);
        sides.insert(toolbar, space.mobile_bar_above());
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::*;
    use crate::components::text_inputs::test_support::{assert_close, find_one};
    use crate::foundations::colors::CupertinoDynamicColor;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::ecs::hierarchy::Children;
    use bevy::math::Rect as MathRect;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{PointerDrag, PointerOut, PointerOver, PointerPress};
    use bevy::picking::pointer::PointerButton;
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::ComputedNode;
    use bevy_ui_foundation::test_support::pointer_at;

    // CUP-08 constants (Flutter
    // `cupertino/desktop_text_selection_toolbar.dart:19-45` and
    // `desktop_text_selection_toolbar_button.dart:15-22,93-99`).
    #[test]
    fn desktop_constants_match_flutter() {
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_SCREEN_PADDING_DP.to_bits(),
            8.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_WIDTH_DP.to_bits(),
            222.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP.to_bits(),
            8.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_PADDING_DP.to_bits(),
            6.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BLUR_SIGMA.to_bits(),
            20.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_SATURATION_BOOST.to_bits(),
            3.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_FONT_SIZE_DP.to_bits(),
            14.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_X_DP.to_bits(),
            8.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_TOP_DP.to_bits(),
            2.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PADDING_BOTTOM_DP.to_bits(),
            5.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_RADIUS_DP.to_bits(),
            4.0f32.to_bits()
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY.to_bits(),
            0.7f32.to_bits()
        );
        // 0xB2FFFFFF / 0xB2303030 fills, 0xFFB8B8B8 / 0xFF5B5B5B border.
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR,
            CupertinoDynamicColor::with_dark(
                Color::srgba_u8(0xFF, 0xFF, 0xFF, 0xB2),
                Color::srgba_u8(0x30, 0x30, 0x30, 0xB2),
            )
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR,
            CupertinoDynamicColor::with_dark(
                Color::srgb_u8(0xB8, 0xB8, 0xB8),
                Color::srgb_u8(0x5B, 0x5B, 0x5B),
            )
        );
        assert_eq!(
            TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR,
            Color::srgba_u8(0, 0, 0, 60)
        );
    }

    #[test]
    fn desktop_saturation_matrix_matches_flutter_formula() {
        // Saturation 3 (`_kToolbarSaturationBoost`): the luma
        // weights 0.213/0.715/0.072 go to (1 - 3) = -2.
        let matrix = cupertino_desktop_toolbar_saturation_matrix(3.0);
        let expected = [
            2.574, -1.43, -0.144, 0.0, 0.0, //
            -0.426, 1.57, -0.144, 0.0, 0.0, //
            -0.426, -1.43, 2.856, 0.0, 0.0, //
            0.0, 0.0, 0.0, 1.0, 0.0,
        ];
        for (actual, expected) in matrix.iter().zip(expected.iter()) {
            assert_close(*actual, *expected);
        }
        // Identity at boost 1; non-finite reads as 1.
        let identity = cupertino_desktop_toolbar_saturation_matrix(f32::NAN);
        assert_close(identity[0], 1.0);
        assert_close(identity[1], 0.0);
        assert_close(identity[6], 1.0);
    }

    #[test]
    fn desktop_origin_shifts_back_by_the_overhang_only() {
        // DesktopTextSelectionToolbarLayoutDelegate: fits -> anchor
        // wins; overhang -> shifted back by the overhang exactly.
        assert_eq!(
            cupertino_desktop_toolbar_origin(
                Vec2::new(10.0, 20.0),
                Vec2::new(222.0, 100.0),
                Vec2::new(400.0, 300.0)
            ),
            Vec2::new(10.0, 20.0)
        );
        // x: 250 + 222 - 400 = 72 over -> 250 - 72 = 178; y fits.
        assert_eq!(
            cupertino_desktop_toolbar_origin(
                Vec2::new(250.0, 20.0),
                Vec2::new(222.0, 100.0),
                Vec2::new(400.0, 300.0)
            ),
            Vec2::new(178.0, 20.0)
        );
        // Both axes overhang.
        assert_eq!(
            cupertino_desktop_toolbar_origin(
                Vec2::new(250.0, 250.0),
                Vec2::new(222.0, 100.0),
                Vec2::new(400.0, 300.0)
            ),
            Vec2::new(178.0, 200.0)
        );
        // Pre-layout bounds: anchor untouched.
        assert_eq!(
            cupertino_desktop_toolbar_origin(
                Vec2::new(10.0, 20.0),
                Vec2::new(222.0, 100.0),
                Vec2::ZERO
            ),
            Vec2::new(10.0, 20.0)
        );
    }

    #[test]
    fn should_show_gates_on_focus_selection_policy_and_cause() {
        let mut state = CupertinoTextFieldState::with_value("hello world");
        state.set_selection(0, 5);
        assert!(
            !cupertino_text_selection_toolbar_should_show(&state),
            "unfocused hides"
        );
        state.focused = true;
        assert!(cupertino_text_selection_toolbar_should_show(&state));
        state.selection_from_keyboard = true;
        assert!(
            !cupertino_text_selection_toolbar_should_show(&state),
            "mobile keyboard selections hide the toolbar"
        );
        state.selection_from_keyboard = false;
        state.selection_form_factor = CupertinoTextSelectionFormFactor::Desktop;
        assert!(
            !cupertino_text_selection_toolbar_should_show(&state),
            "a selection does not open the desktop menu"
        );
        state.selection_form_factor = CupertinoTextSelectionFormFactor::Mobile;
        assert!(cupertino_text_selection_toolbar_should_show(&state));
        state.disabled = true;
        assert!(!cupertino_text_selection_toolbar_should_show(&state));
        state.disabled = false;
        state.set_cursor(5);
        assert!(
            !cupertino_text_selection_toolbar_should_show(&state),
            "collapsed hides"
        );
        // Read-only secure: the policy retains no action, so the
        // toolbar builds nothing (adaptive empty-children shrink).
        let mut secure = CupertinoTextFieldState::with_value("secret");
        secure.focused = true;
        secure.secure = true;
        secure.read_only = true;
        secure.set_selection(0, 6);
        assert!(!cupertino_text_selection_toolbar_should_show(&secure));
    }

    #[test]
    fn desktop_form_factor_zeroes_handles_and_gates_the_magnifier() {
        let mut state = CupertinoTextFieldState::with_value("hello world");
        state.focused = true;
        state.set_selection(0, 5);
        assert!(state.should_show_selection_handles(), "mobile shows");
        assert!(state.magnifier_effectively_enabled());
        state.selection_form_factor = CupertinoTextSelectionFormFactor::Desktop;
        assert!(state.selection_is_desktop());
        assert!(
            !state.should_show_selection_handles(),
            "desktop zero-size handles never show"
        );
        assert!(
            !state.magnifier_effectively_enabled(),
            "desktop gates the loupe off even when enabled"
        );
        // The explicit magnifier opt-out still wins on mobile.
        state.selection_form_factor = CupertinoTextSelectionFormFactor::Mobile;
        state.magnifier_enabled = false;
        assert!(!state.magnifier_effectively_enabled());
    }

    /// 11 glyph centres 10 px apart on one 20 dp line (the
    /// pointer-fixture layout shared with the pointer tests).
    fn synthetic_layout() -> TextLayoutInfo {
        TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..11)
                .map(|index| PositionedGlyph {
                    position: Vec2::new(
                        (super::super::u32_to_f32(u32::try_from(index).unwrap_or(u32::MAX)) + 0.5)
                            * 10.0,
                        10.0,
                    ),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: MathRect::new(0.0, 0.0, 10.0, 20.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                })
                .collect(),
            size: Vec2::new(110.0, 20.0),
            ..TextLayoutInfo::default()
        }
    }

    /// Settles the 125 ms toolbar entry fade (foundation opacity
    /// propagation dims the subtree by it, so painted colours
    /// only read exact at opacity 1 — the wp14 toolbar pattern).
    fn settle_toolbar(app: &mut App) {
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_millis(200),
        ));
        app.update();
    }

    fn find_all<T: Component>(app: &mut App) -> Vec<Entity> {
        let mut typed = app.world_mut().query::<(Entity, &T)>();
        typed.iter(app.world()).map(|(entity, _)| entity).collect()
    }

    /// Spawns a field (mobile or desktop per `desktop`) under a
    /// laid-out parent with the synthetic value layout, returning
    /// `(app, parent, root, surface)`.
    fn lifecycle_fixture(desktop: bool) -> (App, Entity, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let (parent, root) = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            let mut builder = CupertinoTextField::new().value("hello world");
            if desktop {
                builder = builder.selection_form_factor(CupertinoTextSelectionFormFactor::Desktop);
            }
            let root = builder.spawn(&mut commands, parent, &theme);
            (parent, root)
        };
        app.world_mut().flush();
        let value = find_one::<super::super::CupertinoTextFieldValueText>(&mut app);
        app.world_mut().entity_mut(value).insert((
            synthetic_layout(),
            ComputedNode {
                size: Vec2::new(110.0, 20.0),
                content_size: Vec2::new(110.0, 20.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0)),
        ));
        // Laid-out parent (400x300 at centre 200,150) and field
        // root (200x40 at centre 155,30): the field rect in parent
        // coords is (55,10)-(255,50).
        app.world_mut().entity_mut(parent).insert((
            ComputedNode {
                size: Vec2::new(400.0, 300.0),
                content_size: Vec2::new(400.0, 300.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(200.0, 150.0)),
        ));
        app.world_mut().entity_mut(root).insert((
            ComputedNode {
                size: Vec2::new(200.0, 40.0),
                content_size: Vec2::new(200.0, 40.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(155.0, 30.0)),
        ));
        let surface = find_one::<super::super::CupertinoTextFieldSurface>(&mut app);
        (app, parent, root, surface)
    }

    /// CUP-07: a pointer drag that extends the selection spawns
    /// the anchored mobile toolbar automatically; collapsing the
    /// selection and blurring the field retire it. A manually
    /// spawned standalone toolbar (no auto marker) survives.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive spawn/collapse/blur lifecycle scenario"
    )]
    fn auto_toolbar_spawns_on_selection_and_retires_on_collapse_and_blur() {
        let (mut app, parent, root, surface) = lifecycle_fixture(false);
        // Standalone manual toolbar: the lifecycle must not retire it.
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let manual = {
            let mut commands = app.world_mut().commands();
            CupertinoTextSelectionToolbar::new(Rect::from_corners(
                Vec2::new(10.0, 10.0),
                Vec2::new(60.0, 30.0),
            ))
            .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            0
        );

        let hit = HitData::new(surface, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            hit,
            count: 1,
        });
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(25.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(-40.0, 0.0),
            delta: Vec2::new(-40.0, 0.0),
        });
        app.world_mut().flush();
        app.update();
        let autos = find_all::<CupertinoTextSelectionToolbarAuto>(&mut app);
        assert_eq!(autos.len(), 1, "drag selection auto-spawns the toolbar");
        let auto = app
            .world()
            .get::<CupertinoTextSelectionToolbarAuto>(autos[0])
            .unwrap();
        assert_eq!(auto.owner, root);
        assert_eq!(auto.form_factor, CupertinoTextSelectionFormFactor::Mobile);
        let portal = app.world().get::<OverlayPortal>(autos[0]).unwrap();
        assert!(portal.open && portal.dismiss_on_escape);
        assert_eq!(portal.anchor, Some(root));
        // The field rect is (55,10)-(255,50): centre x 155. There is no
        // space above it (10 - 54 - 8 = -52), so the bar is below:
        // 50 + 8 = 58.
        let node = app.world().get::<Node>(autos[0]).unwrap().clone();
        assert_eq!(node.left, Val::Px(155.0));
        assert_eq!(node.top, Val::Px(58.0));

        // Collapse the selection: the toolbar retires.
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(root)
            .unwrap()
            .set_cursor(6);
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            0,
            "collapse retires the auto toolbar"
        );
        assert!(
            app.world().get::<Node>(manual).is_some(),
            "manual toolbar survives"
        );

        // Reselect programmatically (still focused, pointer cause):
        // it respawns.
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(root)
            .unwrap()
            .set_selection(0, 5);
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            1
        );

        // Blur retires it again.
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .clear();
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            0,
            "blur retires the auto toolbar"
        );
        assert!(app.world().get::<Node>(manual).is_some());
    }

    /// CUP-07 dismiss: an Escape-closed portal (open = false)
    /// retires the toolbar and latches the range; the same range
    /// stays retired until the selection changes.
    #[test]
    fn escape_dismissal_latches_until_the_selection_changes() {
        let (mut app, _parent, root, surface) = lifecycle_fixture(false);
        let hit = HitData::new(surface, 0.0, None, None);
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            hit,
            count: 2,
        });
        app.world_mut().flush();
        app.update();
        let autos = find_all::<CupertinoTextSelectionToolbarAuto>(&mut app);
        assert_eq!(autos.len(), 1, "double-press word selection spawns");
        // Simulate the foundation Escape handler closing the portal.
        app.world_mut()
            .get_mut::<OverlayPortal>(autos[0])
            .unwrap()
            .hide();
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            0,
            "dismissed"
        );
        let latch = app
            .world()
            .get::<CupertinoTextSelectionToolbarDismissed>(root)
            .unwrap();
        assert_eq!(latch.range, (6, 11), "word 'world' range latched");
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            0,
            "same range stays dismissed"
        );
        // A changed selection resurrects it and clears the latch.
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(root)
            .unwrap()
            .set_selection(0, 5);
        app.update();
        assert_eq!(
            find_all::<CupertinoTextSelectionToolbarAuto>(&mut app).len(),
            1
        );
        assert!(
            app.world()
                .get::<CupertinoTextSelectionToolbarDismissed>(root)
                .is_none()
        );
    }

    /// Presses `button` on the field at `x` in the synthetic layout.
    fn press(app: &mut App, surface: Entity, button: PointerButton, x: f32, count: u8) {
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer_at(Vec2::new(x, 10.0)),
            button,
            hit: HitData::new(surface, 0.0, None, None),
            count,
        });
        app.world_mut().flush();
        app.update();
    }

    /// Position of the only open auto toolbar, `None` without one.
    fn menu_position(app: &mut App) -> Option<(Val, Val)> {
        let autos = find_all::<CupertinoTextSelectionToolbarAuto>(app);
        assert!(autos.len() < 2, "one toolbar per field");
        let node = app.world().get::<Node>(*autos.first()?)?;
        Some((node.left, node.top))
    }

    /// The actions of the open toolbar.
    fn menu_actions(app: &mut App) -> Vec<CupertinoTextSelectionActionKind> {
        let mut buttons = app
            .world_mut()
            .query::<&CupertinoTextSelectionToolbarButton>();
        let mut actions: Vec<_> = buttons
            .iter(app.world())
            .map(|button| button.action)
            .collect();
        actions.sort_by_key(|action| {
            CupertinoTextSelectionActionKind::ALL
                .iter()
                .position(|kind| kind == action)
        });
        actions
    }

    fn field_state(app: &App, root: Entity) -> &CupertinoTextFieldState {
        app.world().get::<CupertinoTextFieldState>(root).unwrap()
    }

    /// Flutter on macOS: no selection opens the menu.
    #[test]
    fn selections_do_not_open_the_desktop_menu() {
        let (mut app, _parent, root, surface) = lifecycle_fixture(true);
        press(&mut app, surface, PointerButton::Primary, 65.0, 1);
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(25.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(-40.0, 0.0),
            delta: Vec2::new(-40.0, 0.0),
        });
        app.update();
        assert_eq!(field_state(&app, root).selection_range(), Some((2, 6)));
        assert_eq!(menu_position(&mut app), None, "drag");
        press(&mut app, surface, PointerButton::Primary, 65.0, 2);
        assert_eq!(field_state(&app, root).selection_range(), Some((6, 11)));
        assert_eq!(menu_position(&mut app), None, "double click");
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.select_all();
            state.selection_from_keyboard = true;
        }
        app.update();
        assert_eq!(menu_position(&mut app), None, "keyboard");
    }

    /// Flutter `onSecondaryTap` on macOS: the menu is at the pointer, and
    /// the word is only selected outside the selection.
    #[test]
    fn a_secondary_press_opens_the_desktop_menu_at_the_pointer() {
        let (mut app, _parent, root, surface) = lifecycle_fixture(true);
        press(&mut app, surface, PointerButton::Secondary, 85.0, 1);
        let state = field_state(&app, root);
        assert!(state.focused);
        assert_eq!(state.selection_range(), Some((6, 11)), "word selected");
        assert_eq!(
            menu_position(&mut app),
            Some((Val::Px(85.0), Val::Px(10.0)))
        );

        // On the selection: it stays, and the menu moves.
        app.world_mut()
            .get_mut::<CupertinoTextFieldState>(root)
            .unwrap()
            .set_selection(1, 9);
        app.update();
        assert_eq!(menu_position(&mut app), None, "other selection");
        press(&mut app, surface, PointerButton::Secondary, 25.0, 1);
        assert_eq!(field_state(&app, root).selection_range(), Some((1, 9)));
        assert_eq!(
            menu_position(&mut app),
            Some((Val::Px(25.0), Val::Px(10.0)))
        );
        press(&mut app, surface, PointerButton::Secondary, 45.0, 1);
        assert_eq!(field_state(&app, root).selection_range(), Some((1, 9)));
        assert_eq!(
            menu_position(&mut app),
            Some((Val::Px(45.0), Val::Px(10.0)))
        );

        // A secondary drag does not select.
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(105.0, 10.0)),
            button: PointerButton::Secondary,
            distance: Vec2::new(60.0, 0.0),
            delta: Vec2::new(60.0, 0.0),
        });
        app.update();
        assert_eq!(field_state(&app, root).selection_range(), Some((1, 9)));
        assert!(menu_position(&mut app).is_some());
    }

    /// The menu stays inside the root with 8 dp of space.
    #[test]
    fn the_desktop_menu_shifts_back_into_the_root() {
        let (mut app, _parent, _root, surface) = lifecycle_fixture(true);
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer_at(Vec2::new(390.0, 290.0)),
            button: PointerButton::Secondary,
            hit: HitData::new(surface, 0.0, None, None),
            count: 1,
        });
        app.update();
        let Some((Val::Px(left), Val::Px(top))) = menu_position(&mut app) else {
            unreachable!("the menu is open");
        };
        assert_close(left, 400.0 - 8.0 - 222.0);
        // After the end of the text is no word: only Paste and Select All.
        assert_close(top, 2.0f32.mul_add(-23.8, 300.0 - 8.0 - 12.0));
    }

    /// Everything that closes the menu, and a secondary press opens it again
    /// after each of them.
    #[test]
    fn the_desktop_menu_closes() {
        type Close = fn(&mut App, Entity, Entity);
        let closes: [(&str, Close); 7] = [
            ("primary press", |app, _, surface| {
                press(app, surface, PointerButton::Primary, 65.0, 2);
            }),
            ("Escape", |app, _, _| {
                let menu = find_one::<CupertinoTextSelectionToolbarAuto>(app);
                app.world_mut()
                    .get_mut::<OverlayPortal>(menu)
                    .unwrap()
                    .hide();
            }),
            ("action", |app, _, _| {
                let buttons = find_all::<CupertinoTextSelectionToolbarButton>(app);
                app.world_mut()
                    .trigger(bevy::ui_widgets::Activate { entity: buttons[1] });
            }),
            ("edit", |app, root, _| {
                app.world_mut()
                    .get_mut::<CupertinoTextFieldState>(root)
                    .unwrap()
                    .insert_str(root, "x");
            }),
            ("disable", |app, root, _| {
                app.world_mut()
                    .get_mut::<CupertinoTextFieldState>(root)
                    .unwrap()
                    .disabled = true;
            }),
            ("form factor", |app, root, _| {
                let mut state = app
                    .world_mut()
                    .get_mut::<CupertinoTextFieldState>(root)
                    .unwrap();
                state.selection_form_factor = CupertinoTextSelectionFormFactor::Mobile;
                state.set_cursor(0);
            }),
            ("blur", |app, _, _| {
                app.world_mut()
                    .resource_mut::<bevy::input_focus::InputFocus>()
                    .clear();
            }),
        ];
        for (name, close) in closes {
            let (mut app, _parent, root, surface) = lifecycle_fixture(true);
            press(&mut app, surface, PointerButton::Secondary, 85.0, 1);
            assert!(menu_position(&mut app).is_some(), "{name}: open");
            close(&mut app, root, surface);
            app.update();
            app.update();
            assert_eq!(menu_position(&mut app), None, "{name}: closed");
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.disabled = false;
            state.selection_form_factor = CupertinoTextSelectionFormFactor::Desktop;
            app.update();
            assert_eq!(menu_position(&mut app), None, "{name}: stays closed");
            press(&mut app, surface, PointerButton::Secondary, 85.0, 1);
            assert!(menu_position(&mut app).is_some(), "{name}: open again");
        }
    }

    /// Without a selection the menu has no Cut and Copy, and an empty field
    /// has nothing to select.
    #[test]
    fn the_desktop_menu_of_a_caret_offers_paste_and_select_all() {
        use CupertinoTextSelectionActionKind::{Paste, SelectAll};
        for (value, read_only, expected) in [
            ("hello world", false, vec![Paste, SelectAll]),
            ("hello world", true, vec![SelectAll]),
            ("", false, vec![Paste]),
            ("", true, vec![]),
        ] {
            let (mut app, _parent, root, surface) = lifecycle_fixture(true);
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            value.clone_into(&mut state.value);
            state.set_cursor(0);
            state.read_only = read_only;
            app.update();
            // After the end of the text is no word to select.
            press(&mut app, surface, PointerButton::Secondary, 150.0, 1);
            assert!(field_state(&app, root).selection_range().is_none());
            assert_eq!(menu_actions(&mut app), expected, "{value:?} {read_only}");
            assert_eq!(menu_position(&mut app).is_some(), !expected.is_empty());
        }
    }

    /// Flutter on iOS: a secondary press selects the word, and the bar is
    /// above or below the field as for each other selection.
    #[test]
    fn a_secondary_press_selects_the_word_of_a_mobile_field() {
        let (mut app, _parent, root, surface) = lifecycle_fixture(false);
        press(&mut app, surface, PointerButton::Secondary, 85.0, 1);
        assert_eq!(field_state(&app, root).selection_range(), Some((6, 11)));
        assert_eq!(
            menu_position(&mut app),
            Some((Val::Px(155.0), Val::Px(58.0)))
        );
    }

    /// CUP-08: the menu of a desktop field is the vertical 222 dp menu
    /// (not the mobile bar) with the Flutter surface spec and rows.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive desktop spawn scenario"
    )]
    fn desktop_field_spawns_the_desktop_menu_on_a_secondary_press() {
        let (mut app, _parent, root, surface) = lifecycle_fixture(true);
        press(&mut app, surface, PointerButton::Secondary, 65.0, 1);
        settle_toolbar(&mut app);
        let autos = find_all::<CupertinoTextSelectionToolbarAuto>(&mut app);
        assert_eq!(autos.len(), 1);
        let auto = app
            .world()
            .get::<CupertinoTextSelectionToolbarAuto>(autos[0])
            .unwrap();
        assert_eq!(auto.owner, root);
        assert_eq!(auto.form_factor, CupertinoTextSelectionFormFactor::Desktop);
        assert_eq!(
            app.world()
                .get::<CupertinoTextSelectionFormFactor>(autos[0])
                .copied(),
            Some(CupertinoTextSelectionFormFactor::Desktop)
        );
        // Surface: the first child carries the 222dp spec.
        let children = app.world().get::<Children>(autos[0]).unwrap();
        let surface_node = app.world().get::<Node>(children[0]).unwrap().clone();
        assert_eq!(surface_node.width, Val::Px(222.0));
        assert_eq!(surface_node.padding, UiRect::all(Val::Px(6.0)));
        assert_eq!(
            surface_node.border_radius.top_left.x,
            Val::Px(TEXT_SELECTION_DESKTOP_TOOLBAR_RADIUS_DP)
        );
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        assert_eq!(
            app.world().get::<BackgroundColor>(children[0]).unwrap().0,
            theme.resolved_color(&TEXT_SELECTION_DESKTOP_TOOLBAR_BACKGROUND_COLOR)
        );
        assert_eq!(
            app.world().get::<BorderColor>(children[0]).unwrap().top,
            theme.resolved_color(&TEXT_SELECTION_DESKTOP_TOOLBAR_BORDER_COLOR)
        );
        let backdrop = app.world().get::<UiBackdropFilter>(children[0]).unwrap();
        assert_eq!(backdrop.sigma_dp.to_bits(), 20.0f32.to_bits());
        for (actual, expected) in backdrop
            .color_matrix
            .iter()
            .zip(cupertino_desktop_toolbar_saturation_matrix(3.0).iter())
        {
            assert_eq!(actual.to_bits(), expected.to_bits());
        }
        assert!(backdrop.paints());
        let shadow = app.world().get::<BoxShadow>(children[0]).unwrap();
        assert_eq!(shadow.0.len(), 1);
        assert_eq!(
            shadow.0[0].color,
            TEXT_SELECTION_DESKTOP_TOOLBAR_SHADOW_COLOR
        );
        assert_eq!(shadow.0[0].blur_radius, Val::Px(10.0));
        assert_eq!(shadow.0[0].spread_radius, Val::Px(0.5));
        assert_eq!(shadow.0[0].x_offset, Val::Px(0.0));
        assert_eq!(shadow.0[0].y_offset, Val::Px(4.0));
        // Four policy-retained rows (Cut/Copy/Paste/Select All),
        // full width at the Flutter button padding.
        let buttons = find_all::<CupertinoTextSelectionToolbarButton>(&mut app);
        assert_eq!(buttons.len(), 4);
        for button in &buttons {
            let node = app.world().get::<Node>(*button).unwrap();
            assert_eq!(node.width, Val::Percent(100.0));
            assert_eq!(node.padding.left, Val::Px(8.0));
            assert_eq!(node.padding.right, Val::Px(8.0));
            assert_eq!(node.padding.top, Val::Px(2.0));
            assert_eq!(node.padding.bottom, Val::Px(5.0));
            assert_eq!(node.justify_content, JustifyContent::FlexStart);
            let widget = app.world().get::<CupertinoButton>(*button).unwrap();
            assert_eq!(
                widget.pressed_opacity,
                Some(TEXT_SELECTION_DESKTOP_TOOLBAR_BUTTON_PRESSED_OPACITY)
            );
            assert_eq!(widget.alignment, CupertinoButtonAlignment::CenterLeft);
        }
        //effective height: 2*6 + 4 * 23.8 = 107.2 within tolerance.
        let builder = CupertinoDesktopTextSelectionToolbar::new(Vec2::ZERO);
        assert_close(builder.effective_button_height(), 23.8);
        assert_close(builder.effective_height(), 107.2);
    }

    /// CUP-08 hover paint: `PointerOver` fills the desktop button
    /// with the theme primary and turns its label contrasting;
    /// `PointerOut` restores both.
    #[test]
    fn desktop_button_hover_paints_primary_and_contrasting_label() {
        let (mut app, parent, _root, _surface) = lifecycle_fixture(true);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let toolbar = {
            let mut commands = app.world_mut().commands();
            CupertinoDesktopTextSelectionToolbar::new(Vec2::new(20.0, 20.0)).spawn(
                &mut commands,
                parent,
                &theme,
            )
        };
        app.world_mut().flush();
        settle_toolbar(&mut app);
        let button = {
            let mut buttons = app
                .world_mut()
                .query::<(Entity, &CupertinoTextSelectionToolbarButton)>();
            buttons
                .iter(app.world())
                .find(|(_, marker)| marker.action == CupertinoTextSelectionActionKind::Copy)
                .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
        };
        assert_ne!(button, Entity::PLACEHOLDER);
        assert_eq!(
            app.world()
                .get::<CupertinoTextSelectionFormFactor>(toolbar)
                .copied(),
            Some(CupertinoTextSelectionFormFactor::Desktop)
        );
        let label = {
            let mut labels = app
                .world_mut()
                .query::<(Entity, &CupertinoTextSelectionToolbarButtonLabel)>();
            labels
                .iter(app.world())
                .find(|(_, marker)| marker.button == button)
                .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
        };
        let hit = HitData::new(button, 0.0, None, None);
        app.world_mut().trigger(PointerOver {
            entity: button,
            pointer: pointer_at(Vec2::new(30.0, 30.0)),
            hit: hit.clone(),
        });
        app.world_mut().flush();
        app.update();
        let state = app
            .world()
            .get::<CupertinoTextSelectionToolbarButtonState>(button)
            .unwrap();
        assert!(state.hovered, "hover stamps the button state");
        assert_eq!(
            app.world().get::<BackgroundColor>(button).unwrap().0,
            theme.resolved_primary_color()
        );
        assert_eq!(
            app.world().get::<TextColor>(label).unwrap().0,
            theme.resolved_primary_contrasting_color()
        );
        app.world_mut().trigger(PointerOut {
            entity: button,
            pointer: pointer_at(Vec2::new(30.0, 30.0)),
            hit,
        });
        app.world_mut().flush();
        app.update();
        let state = app
            .world()
            .get::<CupertinoTextSelectionToolbarButtonState>(button)
            .unwrap();
        assert!(!state.hovered);
        assert_eq!(
            app.world().get::<BackgroundColor>(button).unwrap().0,
            Color::NONE
        );
        assert_eq!(
            app.world().get::<TextColor>(label).unwrap().0,
            theme.resolved_color(&TEXT_SELECTION_TOOLBAR_TEXT_COLOR)
        );
    }
}

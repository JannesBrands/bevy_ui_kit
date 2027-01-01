//! Text selection toolbar and tap events of the text inputs.

use bevy::clipboard::Clipboard;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::input_focus::AcquireFocus;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerClick, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::hover::PickingInteraction;
use bevy::prelude::EntityEvent;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::time::Time;
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, FlexDirection, GlobalZIndex, JustifyContent, Node,
    OverrideClip, PositionType, UiRect, Val,
};
use bevy::ui_widgets::Button as UiWidgetButton;
use bevy_ui_foundation::date::Locale;
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    AnchorAlign, AnchorSide, OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal,
    OverlayRootViewport, SelectionHandle, SelectionHandleSide, TextSelectionPolicy,
};

use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::events::Activate;
use crate::core::layout::Md3ZLayer;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{ElevationLevel, ThemeElevation};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography_aggregate::Md3TargetPlatform;

use super::interaction::Md3NativeTextEditingEnabled;
use super::keyboard::{copy_selection_action, cut_selection_action, paste_selection_action};
use super::keyboard_traits::TextEditState;
use super::labels::{Md3BuiltInLabel, md3_builtin_label};
use super::text_field::Md3TextField;
use super::text_field_pointer::{ValueTextLayouts, native_active};
use super::text_state::Md3TextFieldState;
use bevy_ui_foundation::{edit_now_ms, self_and_ancestors};

/// One action of an [`Md3TextSelectionToolbar`].
///
/// Mirrors the intents Flutter's Material selection toolbar exposes:
/// `CutSelectionTextIntent`, `CopySelectionTextIntent`, `PasteTextIntent`, and
/// `SelectAllTextIntent` (`text_selection.dart:173-290`,
/// `default_text_editing_shortcuts.dart`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TextSelectionAction {
    /// Removes the selected text and puts it on the clipboard.
    Cut,
    /// Copies the selected text to the clipboard.
    Copy,
    /// Replaces the selection with the clipboard text.
    Paste,
    /// Selects the whole document.
    #[default]
    SelectAll,
}

impl Md3TextSelectionAction {
    /// Every action in Flutter's toolbar order.
    pub const ALL: [Self; 4] = [Self::Cut, Self::Copy, Self::Paste, Self::SelectAll];

    /// Returns `true` when the central selection policy
    /// (found-text-input WP-3/T24; Flutter's default `ToolbarOptions`
    /// matrix, `editable_text.dart:960-981`) allows this action for
    /// the field.
    ///
    /// Policy checks are flag-level: copy/cut additionally need a
    /// non-empty selection at activation time, which the keyboard
    /// dispatch enforces.
    #[must_use]
    pub const fn allowed_by(self, policy: TextSelectionPolicy) -> bool {
        match self {
            Self::Cut => policy.can_cut,
            Self::Copy => policy.can_copy,
            Self::Paste => policy.can_paste,
            Self::SelectAll => policy.can_select_all,
        }
    }

    /// Returns the label Material paints for the action.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::SelectAll => "Select all",
        }
    }

    /// Returns the label for `locale`, resolved by language subtag with an
    /// English fallback (see the crate's built-in label table).
    #[must_use]
    pub fn label_for_locale(self, locale: &Locale) -> &'static str {
        match self {
            Self::Cut => md3_builtin_label(locale, Md3BuiltInLabel::Cut),
            Self::Copy => md3_builtin_label(locale, Md3BuiltInLabel::Copy),
            Self::Paste => md3_builtin_label(locale, Md3BuiltInLabel::Paste),
            Self::SelectAll => md3_builtin_label(locale, Md3BuiltInLabel::SelectAll),
        }
    }
}

/// Emitted on the text field entity when a pointer click lands on the field or
/// one of its children.
///
/// This is the Bevy equivalent of Flutter's `TextField.onTap` callback. The
/// event fires only for enabled fields and before focus is applied.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextFieldTapped {
    /// The text field that was tapped.
    pub entity: Entity,
}

/// Emitted on the search entity when a pointer click lands on the search bar or
/// one of its children.
///
/// This is the Bevy equivalent of Flutter's `SearchBar.onTap` callback. The
/// event fires only for enabled search surfaces, before the search view opens.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3SearchTapped {
    /// The search surface that was tapped.
    pub entity: Entity,
}

/// Emitted on a focused text field when the pointer is pressed
/// outside its subtree (md-inputs WP-6, re-audit MAT-03;
/// md-inputs WP-28-1/MAT-25).
///
/// This is the Bevy equivalent of Flutter's `TextField.onTapOutside`
/// (`material/text_field.dart:307`): it fires only while the field
/// has focus.
///
/// Since WP-28-1 the crate also applies Flutter's default action
/// (`_EditableTextTapOutsideAction`, `editable_text.dart:6958-6989`):
/// - On desktop, and for mouse/stylus pointers on mobile, the field
///   unfocuses unless `unfocus_on_tap_outside` is `false`.
/// - Touch pointers on mobile keep focus while the notification still
///   fires (md-inputs WP-29-1/MAT-25; the host touch profile or build
///   platform selects the mobile branch).
///
/// The tap-up counterpart stays notification-only, as in Flutter;
/// [`Md3TextFieldTapUpOutside`] is that counterpart (`onTapUpOutside`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextFieldTapOutside {
    /// The focused text field that was tapped outside of.
    pub entity: Entity,
}

/// Emitted on a focused text field when the pointer is released
/// outside its subtree (md-inputs WP-6, re-audit MAT-03).
///
/// The tap-up counterpart of [`Md3TextFieldTapOutside`], mirroring
/// Flutter's `TextField.onTapUpOutside`
/// (`material/text_field.dart:307`): it fires when the field held
/// focus at the preceding outside tap-down (Flutter's
/// `_hadFocusOnTapDown` latch, `editable_text.dart:5732-5745`), so
/// it still arrives after the tap-down's default unfocus.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextFieldTapUpOutside {
    /// The focused text field that was tapped up outside of.
    pub entity: Entity,
}

/// Emitted on a text field when the secondary pointer button is
/// pressed on the field (md-inputs WP-28-1/MAT-25).
///
/// This is the Bevy equivalent of Flutter's secondary-tap handling
/// (`widgets/text_selection.dart:2910-2933`). The press focuses the
/// field without firing [`Md3TextFieldTapped`].
///
/// - On macOS/iOS it selects the word when the tap lands outside the
///   current selection (`selectWord` + `showToolbar`).
/// - On Linux/Windows/Android/Fuchsia it only places the caret when the
///   field was unfocused (`selectPosition`) and toggles the toolbar
///   (md-inputs WP-29-1/MAT-25).
///
/// The anchored toolbar portal is enabled by default and opens even
/// with a collapsed caret at the press point. The event carries the
/// press position so hosts can anchor their own context menu there.
/// Primary presses keep the existing caret/word/paragraph placement.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct Md3TextFieldSecondaryTap {
    /// The text field that received the secondary press.
    pub entity: Entity,
    /// Window position of the secondary press.
    pub position: Vec2,
}

/// Emitted on the toolbar entity when a selection action is activated.
///
/// An anchored field toolbar applies the action to its owner when a
/// [`Clipboard`] resource is available and does not emit this event. Without a
/// clipboard resource, or for a standalone toolbar, the event is emitted on the
/// toolbar so the host can apply it.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextSelectionActionRequested {
    /// Toolbar entity the action belongs to.
    pub entity: Entity,
    /// Requested action.
    pub action: Md3TextSelectionAction,
}

/// Marks one action button of an [`Md3TextSelectionToolbar`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextSelectionToolbarButton {
    /// Owning toolbar entity.
    pub toolbar: Entity,
    /// Action performed by this button.
    pub action: Md3TextSelectionAction,
}

/// Vertical gap in dp between an anchored selection toolbar and
/// its anchor (found-text-input WP-11/M02: the portal's `Above`
/// placement offset).
pub const MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP: f32 = 8.0;

/// Links an anchored toolbar portal (see
/// [`Md3TextSelectionToolbar::spawn_anchored`]) to the text field
/// whose selection drives its open state.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3AnchoredSelectionToolbar {
    /// Text-field owner entity carrying the selection state.
    pub owner: Entity,
}

/// Builder for a compact Material text-selection toolbar.
///
/// Flutter renders the selection menu as an overlay anchored to the selection
/// (`TextSelectionToolbar`, `text_selection_toolbar.dart`): a 44 dp pill with a
/// 22 dp radius, `surface` fill, 1 dp elevation, and text buttons padded with
/// `14.5` dp at the ends and `9.5` dp in the middle
/// (`text_selection_toolbar_text_button.dart:31-63`).
///
/// The crate renders the same surface so a host can position it next to a
/// selection; anchoring, overflow, and magnifier plumbing stay
/// host/framework concerns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3TextSelectionToolbar {
    actions: Vec<Md3TextSelectionAction>,
}

impl Default for Md3TextSelectionToolbar {
    fn default() -> Self {
        Self::new()
    }
}

impl Md3TextSelectionToolbar {
    /// Creates a toolbar with every Material action.
    #[must_use]
    pub fn new() -> Self {
        Self {
            actions: Md3TextSelectionAction::ALL.to_vec(),
        }
    }

    /// Replaces the action list, preserving the given order.
    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = Md3TextSelectionAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Drops every action the central selection policy refuses for
    /// the field (found-text-input WP-3/T24), preserving toolbar
    /// order.
    ///
    /// For example, a read-only obscured field gets an empty toolbar,
    /// a read-only field keeps Copy + Select all, and an obscured
    /// writable field keeps Paste + Select all (Flutter's default
    /// `ToolbarOptions`, `editable_text.dart:965-981`).
    #[must_use]
    pub fn retaining_allowed_with(mut self, policy: TextSelectionPolicy) -> Self {
        self.actions.retain(|action| action.allowed_by(policy));
        self
    }

    /// Spawns the toolbar surface below `parent`.
    ///
    /// Each action is a real `bevy_ui_widgets::Button` and emits
    /// [`Md3TextSelectionActionRequested`] on the returned toolbar entity.
    pub fn spawn(&self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        self.spawn_buttons(parent, theme, true)
    }

    /// Spawns the toolbar buttons. Standalone toolbars keep a `TabIndex` so
    /// keyboard activation works; anchored toolbars leave it out so a pointer
    /// press does not move focus away from the field.
    fn spawn_buttons(
        &self,
        parent: &mut ChildSpawnerCommands<'_>,
        theme: &Md3Theme,
        focusable: bool,
    ) -> Entity {
        let scheme = theme.color_scheme();
        let font_size = 14.0 * theme.effective_text_scale();
        let count = self.actions.len();
        let mut entity = parent.spawn((
            Node {
                height: Val::Px(44.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(22.0)),
                ..Node::default()
            },
            BackgroundColor(scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ThemeElevation::new(ElevationLevel::Level1),
            Md3A11yMeta::new(Md3A11yRole::Region).with_label(md3_builtin_label(
                &theme.locale,
                Md3BuiltInLabel::TextSelection,
            )),
        ));
        let toolbar = entity.id();
        entity.with_children(|row| {
            for (index, action) in self.actions.iter().copied().enumerate() {
                let (start, end) = toolbar_button_padding(index, count);
                let mut button = row.spawn((
                    Md3TextSelectionToolbarButton { toolbar, action },
                    bevy_ui_foundation::TapSlopGuard,
                    UiWidgetButton,
                    PickingInteraction::default(),
                    Md3FocusRing::new(),
                    Md3A11yMeta::new(Md3A11yRole::Button)
                        .with_label(action.label_for_locale(&theme.locale)),
                    Node {
                        height: Val::Px(44.0),
                        padding: UiRect::axes(Val::Px(0.0), Val::Px(0.0)),
                        margin: UiRect::new(
                            Val::Px(start),
                            Val::Px(end),
                            Val::Px(0.0),
                            Val::Px(0.0),
                        ),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..Node::default()
                    },
                    BackgroundColor(Color::NONE),
                ));
                if focusable {
                    button.insert(TabIndex(0));
                }
                // `bevy_ui_widgets::ButtonPlugin` maps both pointer clicks and
                // keyboard activation onto `Activate`, so a single observer
                // reports each activation exactly once.
                button.observe(on_selection_toolbar_activate);
                button.with_children(|label| {
                    label.spawn((
                        Text::new(action.label_for_locale(&theme.locale)),
                        TextFont {
                            font_size: FontSize::Px(font_size),
                            ..TextFont::default()
                        },
                        TextColor(scheme.on_surface),
                        ThemeTextColor::new(SemanticToken::OnSurface),
                        // Decorative label: the hit belongs to the
                        // toolbar button root.
                        Pickable::IGNORE,
                    ));
                });
            }
        });
        entity.id()
    }

    /// Spawns the toolbar in an [`OverlayPortal`] anchored above
    /// `anchor` (found-text-input WP-11/M02).
    ///
    /// The portal parents under `parent` (the field root) and
    /// anchors to `anchor` (the field's value entity), placed
    /// `Above` + `Center` with a `gap_dp` main-axis offset, or below if
    /// there is no space above; the foundation portal positioning resolves
    /// the rect each frame. The portal starts closed and
    /// `sync_md3_anchored_toolbars_system` opens it while `owner` carries a
    /// selection or an active toolbar override. Actions should already be
    /// policy-filtered ([`Self::retaining_allowed_with`]); button activation
    /// applies the action to the owner field.
    pub fn spawn_anchored(
        &self,
        commands: &mut Commands,
        parent: Entity,
        anchor: Entity,
        owner: Entity,
        theme: &Md3Theme,
        gap_dp: f32,
    ) -> Entity {
        let placement = OverlayAnchorPlacement {
            side: AnchorSide::Above,
            align: AnchorAlign::Center,
            offset: Vec2::new(0.0, -gap_dp.max(0.0)),
        };
        let portal = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    ..Node::default()
                },
                OverlayPortal {
                    anchor: Some(anchor),
                    anchor_placement: Some(placement),
                    dismiss_on_scrim: false,
                    dismiss_on_escape: false,
                    open: false,
                    maintain_state: true,
                },
                Md3AnchoredSelectionToolbar { owner },
                // The field has no space for the toolbar: it leaves the
                // field, stays on the screen, and is painted over
                // everything else, like in Flutter's overlay.
                OverlayRootViewport,
                OverlayFlipToFit::new(MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP),
                GlobalZIndex(Md3ZLayer::Tooltip.z_index()),
                OverrideClip,
            ))
            .observe(keep_field_focus)
            .observe(stop_toolbar_press)
            .observe(stop_toolbar_click)
            .observe(stop_toolbar_drag)
            .observe(stop_toolbar_release)
            .id();
        // Keep the overlay portal ahead of the field's own decoration
        // children so default-on toolbars do not reorder content
        // traversal.
        commands.entity(parent).insert_children(0, &[portal]);
        commands.entity(portal).with_children(|child| {
            self.spawn_buttons(child, theme, false);
        });
        portal
    }
}

/// Opens each anchored toolbar portal while its owner field is focused and
/// carries a selection or a toolbar override.
pub(super) fn sync_md3_anchored_toolbars_system(
    mut portals: Query<(&Md3AnchoredSelectionToolbar, &mut OverlayPortal)>,
    fields: Query<&Md3TextFieldState>,
) {
    for (link, mut portal) in &mut portals {
        let open = fields
            .get(link.owner)
            .is_ok_and(Md3TextFieldState::selection_toolbar_open);
        if portal.open != open {
            portal.open = open;
        }
    }
}

/// Md3 handle drag (found-text-input WP-11/M02): dragging a
/// foundation selection handle moves only its endpoint of the
/// field's selection, hit-tested through the same WP-6 glyph
/// mapping as the field pointer path.
///
/// The foundation's own handle observer runs first and no-ops here
/// (the field root carries no `SelectableTextState`); the field's
/// drag-select observer steps aside for handle targets (see
/// `text_field_pointer`).
#[allow(
    clippy::too_many_arguments,
    reason = "one pointer observer over the field state, its value layout, and the native-editing probe"
)]
pub(super) fn on_md3_selection_handle_drag(
    drag: On<PointerDrag>,
    native_editing: Option<Res<Md3NativeTextEditingEnabled>>,
    handles: Query<&SelectionHandle>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    values: ValueTextLayouts,
) {
    if native_active(native_editing.as_deref()) {
        return;
    }
    let Ok(handle) = handles.get(drag.entity) else {
        return;
    };
    let (owner, side) = (handle.owner, handle.side);
    let placement = {
        let Ok((state, disabled)) = fields.get(owner) else {
            return;
        };
        if disabled.is_some() || !state.enabled || !state.can_select() {
            return;
        }
        let Some(range) = state.selection_grapheme_range() else {
            return;
        };
        let hit = values.hit(
            owner,
            grapheme_count(&state.display_text()),
            state.char_count(),
            drag.pointer.position,
            false,
        );
        (range, hit)
    };
    let (range, Some(hit)) = placement else {
        return;
    };
    if let Ok((mut state, _)) = fields.get_mut(owner) {
        match side {
            SelectionHandleSide::Start => {
                state.set_selection_grapheme(hit.grapheme.min(range.1), range.1);
            }
            SelectionHandleSide::End => {
                state.set_selection_grapheme(range.0, hit.grapheme.max(range.0));
            }
            _ => {}
        }
    }
}

impl Md3TextField {
    /// Shows foundation selection handles at the selection
    /// endpoints while the field is focused with a selection
    /// (found-text-input WP-11/M02; Flutter's text-selection
    /// handles, `widgets/text_selection.dart:553-590`).
    ///
    /// Opt-in, default off; enabling it changes no existing behaviour.
    /// Dragging a handle moves only its endpoint (headless path; the
    /// native `TextInputPlugin` path steps aside like the pointer
    /// observers).
    #[must_use]
    pub const fn selection_handles(mut self, enabled: bool) -> Self {
        self.selection_handles_enabled = enabled;
        self
    }

    /// Spawns the selection toolbar in an overlay portal anchored
    /// above the value text while focused with a selection or a
    /// secondary-tap toolbar override active (found-text-input
    /// WP-11/M02; md-inputs WP-29-1/MAT-25 + WP-30-1/MAT-32),
    /// policy-filtered at spawn (WP-3/T24: an obscured field's toolbar
    /// carries no Copy/Cut).
    ///
    /// Default `true` (Flutter's context menu/toolbar default); pass
    /// `false` to opt out.
    #[must_use]
    pub const fn selection_toolbar(mut self, enabled: bool) -> Self {
        self.selection_toolbar_enabled = enabled;
        self
    }
}

/// Spawns the opt-in foundation selection handles under
/// `content_row` for `owner` and registers the Md3 handle-drag
/// observer on both knobs (WP-11/M02; extracted from `text_field.rs`
/// for the size limit). The caret paint pass positions the knobs
/// beside the selection pool.
pub(super) fn spawn_md3_selection_handles(
    commands: &mut Commands,
    content_row: Entity,
    owner: Entity,
    handle_color: Option<Color>,
) {
    let (start_handle, end_handle) =
        bevy_ui_foundation::spawn_selection_handles(commands, content_row, owner);
    // WP-26-11/MAT-01: `TextSelectionThemeData.selectionHandleColor`
    // repaints both knobs when themed (snapshot at spawn).
    if let Some(color) = handle_color {
        commands.entity(start_handle).insert(BackgroundColor(color));
        commands.entity(end_handle).insert(BackgroundColor(color));
    }
    commands
        .entity(start_handle)
        .observe(on_md3_selection_handle_drag);
    commands
        .entity(end_handle)
        .observe(on_md3_selection_handle_drag);
}

/// Spawns the field's anchored selection toolbar, policy-filtered
/// at spawn from the field flags (WP-11/M02; extracted from
/// `text_field.rs` for the size limit).
pub(super) fn spawn_md3_anchored_toolbar(
    commands: &mut Commands,
    owner: Entity,
    anchor: Entity,
    theme: &Md3Theme,
    obscure_text: bool,
    read_only: bool,
    disabled: bool,
) {
    let policy = TextSelectionPolicy::new(obscure_text, read_only, disabled);
    let toolbar = Md3TextSelectionToolbar::new().retaining_allowed_with(policy);
    toolbar.spawn_anchored(
        commands,
        owner,
        anchor,
        owner,
        theme,
        MD3_SELECTION_TOOLBAR_ANCHOR_GAP_DP,
    );
}

/// Returns the start/end padding of a toolbar button at `index` of `count`.
///
/// Flutter pads the outer buttons by 14.5 dp and the middle ones by 9.5 dp
/// (`text_selection_toolbar_text_button.dart:31-63`).
const fn toolbar_button_padding(index: usize, count: usize) -> (f32, f32) {
    const END_PADDING: f32 = 14.5;
    const MIDDLE_PADDING: f32 = 9.5;
    let first = index == 0;
    let last = index + 1 == count;
    let start = if first { END_PADDING } else { MIDDLE_PADDING };
    let end = if last { END_PADDING } else { MIDDLE_PADDING };
    (start, end)
}

/// Keeps the field focus when the toolbar is pressed. The focus request would
/// otherwise bubble to the window and clear the focused field.
fn keep_field_focus(mut request: On<AcquireFocus>) {
    request.propagate(false);
}

/// Keeps the pointer events of the toolbar from the field, its parent in the
/// tree. In Flutter, the toolbar is in an overlay and the field gets none.
fn stop_toolbar_press(mut event: On<PointerPress>) {
    event.propagate(false);
}

fn stop_toolbar_click(mut event: On<PointerClick>) {
    event.propagate(false);
}

fn stop_toolbar_drag(mut event: On<PointerDrag>) {
    event.propagate(false);
}

fn stop_toolbar_release(mut event: On<PointerRelease>) {
    event.propagate(false);
}

/// Applies the action of the activated button to the field of the toolbar.
/// Without a field or a [`Clipboard`], it emits
/// [`Md3TextSelectionActionRequested`] instead.
#[allow(
    clippy::too_many_arguments,
    reason = "observer resolves the toolbar, owner state, clipboard, clock, and platform"
)]
fn on_selection_toolbar_activate(
    activate: On<Activate>,
    buttons: Query<&Md3TextSelectionToolbarButton>,
    toolbars: Query<&Md3AnchoredSelectionToolbar>,
    parents: Query<&ChildOf>,
    mut fields: Query<(&mut Md3TextFieldState, Option<&Md3Disabled>)>,
    mut clipboard: Option<ResMut<Clipboard>>,
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    mut commands: Commands,
) {
    let Some(&Md3TextSelectionToolbarButton { toolbar, action }) =
        self_and_ancestors(activate.entity, &parents).find_map(|entity| buttons.get(entity).ok())
    else {
        return;
    };
    let owner = self_and_ancestors(toolbar, &parents)
        .find_map(|entity| toolbars.get(entity).ok())
        .map(|link| link.owner);
    if let Some(owner) = owner
        && let Some(clipboard) = clipboard.as_deref_mut()
        && let Ok((mut state, disabled)) = fields.get_mut(owner)
    {
        if disabled.is_none() && state.enabled {
            let platform = theme.as_deref().map_or_else(
                Md3TargetPlatform::current,
                Md3Theme::effective_target_platform,
            );
            let now_ms = edit_now_ms(time.as_deref());
            apply_toolbar_action(
                action,
                owner,
                &mut state,
                platform,
                clipboard,
                now_ms,
                &mut commands,
            );
        }
        return;
    }
    commands.trigger(Md3TextSelectionActionRequested {
        entity: toolbar,
        action,
    });
}

/// Applies `action` to `state` and closes the toolbar. As in Flutter's
/// `EditableTextState`, `Copy` removes the selection on Android and Fuchsia,
/// and `Select all` leaves the toolbar open on mobile platforms.
fn apply_toolbar_action(
    action: Md3TextSelectionAction,
    owner: Entity,
    state: &mut Md3TextFieldState,
    platform: Md3TargetPlatform,
    clipboard: &mut Clipboard,
    now_ms: u64,
    commands: &mut Commands,
) {
    use Md3TextSelectionAction::{Copy, Cut, Paste, SelectAll};

    let policy = state.edit_selection_policy();
    let editable = !state.edit_read_only();
    let has_selection = state
        .edit_selected_text()
        .is_some_and(|text| !text.is_empty());
    let allowed = match action {
        Copy => policy.can_copy && has_selection,
        Cut => editable && policy.can_cut && has_selection,
        Paste => editable && policy.can_paste,
        SelectAll => policy.can_select_all,
    };
    if !allowed {
        return;
    }
    let android = matches!(
        platform,
        Md3TargetPlatform::Android | Md3TargetPlatform::Fuchsia
    );
    match action {
        Copy => {
            copy_selection_action(state, owner, Some(clipboard), commands);
            if android && let Some((_, end)) = state.selection_grapheme_range() {
                state.set_selection_grapheme(end, end);
            }
        }
        Cut => cut_selection_action(state, owner, editable, Some(clipboard), commands, now_ms),
        Paste => paste_selection_action(state, owner, editable, Some(clipboard), commands, now_ms),
        SelectAll => state.edit_select_all(),
    }
    let mobile = android || platform == Md3TargetPlatform::Ios;
    state.selection_toolbar_override = Some(mobile && action == SelectAll);
}

#[cfg(test)]
mod tests {
    use super::{Md3TextSelectionAction, Md3TextSelectionToolbar};
    use bevy_ui_foundation::TextSelectionPolicy;

    // Found-text-input WP-3/T24 (Flutter `editable_text.dart:965-981`,
    // default `ToolbarOptions`): filtering drops refused actions and
    // preserves toolbar order.
    #[test]
    fn retaining_allowed_with_filters_by_the_central_policy() {
        let actions = |policy: TextSelectionPolicy| {
            Md3TextSelectionToolbar::new()
                .retaining_allowed_with(policy)
                .actions
        };

        // Read-only plain: methods that mutate (Cut/Paste) are refused.
        assert_eq!(
            actions(TextSelectionPolicy::new(false, true, false)),
            [
                Md3TextSelectionAction::Copy,
                Md3TextSelectionAction::SelectAll
            ]
        );
        // Obscured writable: Copy/Cut refused, Paste/SelectAll kept.
        assert_eq!(
            actions(TextSelectionPolicy::new(true, false, false)),
            [
                Md3TextSelectionAction::Paste,
                Md3TextSelectionAction::SelectAll
            ]
        );
        // Read-only obscured: the toolbar is empty.
        assert_eq!(
            actions(TextSelectionPolicy::new(true, true, false)),
            Vec::<Md3TextSelectionAction>::new()
        );
        // Unrestricted: every action survives.
        assert_eq!(
            actions(TextSelectionPolicy::unrestricted()),
            Md3TextSelectionAction::ALL.to_vec()
        );
    }
}

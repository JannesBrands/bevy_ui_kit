//! `UiSelectableText`: Flutter's read-only selectable text
//! (found-text-input WP-11/M01, simplified to the single-text case).
//!
//! Flutter's `SelectableText` (`material/selectable_text.dart:148-211`)
//! renders a `Text` the user can select and copy from, with
//! `showCursor = false` and `cursorWidth = 2.0` by default
//! (`selectable_text.dart:173,182`) and interactive selection on
//! (`:190`).
//!
//! This builder is the foundation composition of that widget: a real
//! Bevy `Text` entity tree (spawned through [`UiText`](super::UiText),
//! so scaler/default-style syncs apply unchanged) and a
//! [`SelectableTextState`] holding a read-only grapheme
//! [`TextEditCore`](crate::TextEditCore).
//!
//! On top of that state it adds pointer press/drag selection through
//! the shared glyph hit-test (WP-6), selection paint by span
//! splitting, optional [`SelectionHandle`](super::SelectionHandle)s,
//! an optional caret (only when `show_cursor` is set — the Flutter
//! default paints none), and an optional portal-anchored toolbar
//! (WP-11/M02).
//!
//! Deliberate simplifications, recorded against the plan verdicts:
//!
//! * **Single-run limitation (TXT-02, scheduled for a later wave):**
//!   this widget is a single text run on one entity tree only.
//!   There is no cross-entity `SelectionArea` / `SelectionContainer`
//!   selection model (Flutter's `selection_area.dart:46`): a drag
//!   cannot extend a selection across sibling widgets, and no
//!   registry coordinates selection between multiple
//!   `UiSelectableText` roots.
//!
//!   Adding that needs a cross-entity selection registry and a
//!   different paint sync, so it is scheduled for a later wave rather
//!   than patched onto the single-run path (M01).
//! * `UiText` spans and limits are not carried — there is no
//!   authored multi-span projection: the paint sync owns the text
//!   sections (before / selected / after), so authored spans are
//!   dropped at spawn and `UiTextLimits` is stripped (selection
//!   paint and limits rewriting would fight over the same `Text`
//!   string).
//!
//!   Multi-section text goes through `UiText`; selectable text is the
//!   plain single-run case.
//! * No magnifier (M02 verdict, TXT-02): there is no touch
//!   magnifier/loupe projection for handle drags; handles +
//!   toolbar cover the desktop share of Flutter's touch selection
//!   UI, and magnifier support is deferred with the later-wave
//!   multi-text selection work above.
//! * Copy writes the Bevy `Clipboard` resource when the host
//!   installed one (the WP-8/T23 pattern); without it the copy is
//!   reported as a [`SelectableTextCopyRequested`] event for the
//!   host to service, never silently dropped.

use super::default_text_style::{UiTextBaseStyle, UiTextLimitsSuppressed};
use super::selection_handles::{
    SelectionHandle, SelectionHandleSide, is_selection_handle, selection_handle_insets,
    selection_handle_position, spawn_selection_handles,
};
use super::text::UiText;
use super::text_hit::{TextGlyphHit, grapheme_hit_at_pointer};
use super::text_layout_metrics::TextLayoutMetrics;
use super::text_limits::{UiTextLimits, UiTextTruncationState};
use super::text_scaler_sync::UiTextBaseFontSize;
use crate::core::{IntoUiElement, Styled, UiStyle};
use crate::input::{
    OverlayAnchorPlacement, OverlayFlipToFit, OverlayPortal, OverlayRootViewport, PointerSpace,
    TextSelectionPolicy,
};
use crate::text::grapheme_count;
use crate::text_edit_selection::TextAffinity;
use bevy::clipboard::Clipboard;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::{HookContext, RemovedComponents};
use bevy::ecs::observer::On;
use bevy::ecs::query::{Changed, Or};
use bevy::ecs::system::{Commands, Query, ResMut, SystemParam};
use bevy::ecs::world::DeferredWorld;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{PointerDrag, PointerPress};
use bevy::picking::hover::PickingInteraction;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::{EntityEvent, Visibility};
use bevy::text::{
    ComputedTextBlock, TextBackgroundColor, TextColor, TextFont, TextLayoutInfo, TextSpan,
};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, FlexDirection, GlobalZIndex,
    JustifyContent, Node, OverrideClip, PositionType, UiGlobalTransform, UiRect, Val,
};
use bevy::ui_widgets::{Activate, Button as UiWidgetButton};
use std::collections::HashMap;

/// Gap in logical pixels between the anchored toolbar and the text
/// block (the portal's `Above` placement offset).
pub const SELECTABLE_TEXT_TOOLBAR_GAP_DP: f32 = 8.0;

/// `GlobalZIndex` of selection toolbars. It is above menus and scrims, like
/// a toolbar in Flutter's overlay.
pub const SELECTION_TOOLBAR_Z_INDEX: i32 = 4;

/// Default selection highlight painted under the selected span.
///
/// Flutter's default `SelectionStyle` selection colour is theme driven;
/// the foundation default is a translucent accent hosts can restyle per
/// builder.
pub const DEFAULT_SELECTABLE_SELECTION_COLOR: Color = Color::srgba(0.35, 0.55, 1.0, 0.4);

/// Neutral toolbar surface painted by [`UiSelectableText`]'s
/// built-in toolbar (design crates restyle their own variants).
pub const SELECTABLE_TEXT_TOOLBAR_SURFACE_COLOR: Color = Color::srgb(0.16, 0.16, 0.18);

/// Resolves the entity whose layout paints an owner's text (the
/// builder's text child; the owner itself for hand-assembled
/// single-entity states).
pub(super) fn resolved_text_entity(owner: Entity, state: &SelectableTextState) -> Entity {
    if state.text_entity == Entity::PLACEHOLDER {
        owner
    } else {
        state.text_entity
    }
}

/// Read-only selection state of one [`UiSelectableText`] root.
///
/// The grapheme [`TextEditCore`](crate::TextEditCore) is the single
/// source of truth for value/caret/selection (WP-2 coordinates);
/// this widget never mutates the value through its UI — hosts may
/// replace the text through [`Self::set_text`], which the paint
/// sync re-renders.
///
/// Pointer observers, selection handles, and the toolbar all write
/// through the same setters a host uses.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(
    on_remove = despawn_selectable_toolbar,
    on_despawn = despawn_selectable_toolbar
)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags mirror Flutter SelectableText options (showCursor, enableInteractiveSelection) plus WP-11 handle/toolbar opt-ins"
)]
pub struct SelectableTextState {
    /// Grapheme editing core holding the (never user-edited) value.
    core: crate::TextEditCore,
    /// The Bevy `Text` entity carrying the painted sections.
    text_entity: Entity,
    /// Whether a caret paints at the selection extent
    /// (`SelectableText.showCursor`, default `false`,
    /// `selectable_text.dart:173`).
    pub show_cursor: bool,
    /// Caret width in logical pixels (`cursorWidth`, default `2.0`,
    /// `selectable_text.dart:182`).
    pub cursor_width: f32,
    /// Highlight painted under the selected span.
    pub selection_color: Color,
    /// Whether pointer selection gestures are enabled
    /// (`enableInteractiveSelection`, default `true`,
    /// `selectable_text.dart:190`).
    pub interactive_selection: bool,
    /// Whether handle knobs were spawned for this owner.
    handles_enabled: bool,
    /// Whether the anchored toolbar portal was spawned.
    toolbar_enabled: bool,
    /// Spawned handle entities `(start, end)` when enabled.
    handle_entities: Option<(Entity, Entity)>,
    /// Spawned caret node (painted only while `show_cursor`).
    caret_entity: Option<Entity>,
    /// Spawned toolbar portal entity when `toolbar_enabled`.
    toolbar_entity: Option<Entity>,
    /// Span children the paint sync spawned (despawned on repaint).
    paint_entities: Vec<Entity>,
    /// Sections the paint sync last wrote (change detection).
    painted_segments: Vec<String>,
    /// Selection colour the paint sync last wrote (a colour-only
    /// change repaints even when the sections are unchanged).
    painted_selection_color: Color,
}

impl SelectableTextState {
    /// Creates a state for `text` with Flutter's `SelectableText`
    /// defaults: no caret, `2.0` cursor width, interactive
    /// selection on, handles on, toolbar off.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        let core = crate::TextEditCore::with_value(text.into());
        Self {
            core,
            text_entity: Entity::PLACEHOLDER,
            show_cursor: false,
            cursor_width: 2.0,
            selection_color: DEFAULT_SELECTABLE_SELECTION_COLOR,
            interactive_selection: true,
            handles_enabled: true,
            toolbar_enabled: false,
            handle_entities: None,
            caret_entity: None,
            toolbar_entity: None,
            paint_entities: Vec::new(),
            painted_segments: Vec::new(),
            painted_selection_color: DEFAULT_SELECTABLE_SELECTION_COLOR,
        }
    }

    /// Returns the painted text entity (the `Text` child carrying
    /// the sections), or `Entity::PLACEHOLDER` before the builder
    /// wires it.
    #[must_use]
    pub const fn text_entity(&self) -> Entity {
        self.text_entity
    }

    /// Returns the grapheme core (value mutations through it are
    /// picked up by the paint sync on the next frame).
    #[must_use]
    pub const fn core(&self) -> &crate::TextEditCore {
        &self.core
    }

    /// Returns the grapheme core mutably; see [`Self::core`].
    pub const fn core_mut(&mut self) -> &mut crate::TextEditCore {
        &mut self.core
    }

    /// The displayed value.
    #[must_use]
    pub fn text(&self) -> &str {
        self.core.value()
    }

    /// Replaces the displayed text, clamping caret/selection into
    /// the new value (the paint sync re-renders the sections).
    pub fn set_text(&mut self, text: impl Into<String>) {
        let cursor = self.core.cursor();
        let anchor = self.core.anchor();
        self.core
            .sync_from_parts_preserving_history(text.into(), cursor, anchor);
    }

    /// Number of grapheme clusters in the value.
    #[must_use]
    pub fn grapheme_len(&self) -> usize {
        self.core.grapheme_len()
    }

    /// Caret grapheme index.
    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.core.cursor()
    }

    /// Caret affinity (upstream at a soft-wrap boundary).
    #[must_use]
    pub const fn caret_affinity(&self) -> TextAffinity {
        self.core.affinity()
    }

    /// Ordered `(start, end)` selection range, or `None` when
    /// collapsed/unset.
    #[must_use]
    pub fn selection_range(&self) -> Option<(usize, usize)> {
        self.core.selection_range()
    }

    /// The selected substring, or `""` when nothing is selected.
    #[must_use]
    pub fn selected_text(&self) -> String {
        self.core.selected_text()
    }

    /// Whether a non-empty selection exists.
    #[must_use]
    pub fn has_selection(&self) -> bool {
        self.core.has_selection()
    }

    /// Selection policy flags for this read-only surface.
    ///
    /// Copy and select-all follow WP-3's matrix for `read_only = true`
    /// (Flutter `editable_text.dart:965-981`); with
    /// `interactive_selection` off, selection itself is refused as
    /// well.
    #[must_use]
    pub const fn selection_policy(&self) -> TextSelectionPolicy {
        let mut policy = TextSelectionPolicy::new(false, true, false);
        if !self.interactive_selection {
            policy.can_select = false;
            policy.can_select_all = false;
        }
        policy
    }

    /// Whether the current selection may be copied (policy allows
    /// it, selection is non-empty).
    #[must_use]
    pub fn can_copy(&self) -> bool {
        self.selection_policy().can_copy && self.has_selection()
    }

    /// Whether interactive selection gestures are accepted.
    #[must_use]
    pub const fn can_select(&self) -> bool {
        self.interactive_selection
    }

    /// Whether handles were spawned for this owner.
    #[must_use]
    pub const fn handles_enabled(&self) -> bool {
        self.handles_enabled
    }

    /// Whether the anchored toolbar portal was spawned.
    #[must_use]
    pub const fn toolbar_enabled(&self) -> bool {
        self.toolbar_enabled
    }

    /// Places the caret at `grapheme` (clamped), clearing the
    /// selection anchor.
    pub fn set_cursor(&mut self, grapheme: usize) {
        self.core.set_cursor(grapheme);
    }

    /// Places the caret at `grapheme` with `affinity`.
    pub fn set_cursor_with_affinity(&mut self, grapheme: usize, affinity: TextAffinity) {
        self.core.set_cursor_with_affinity(grapheme, affinity);
    }

    /// Sets anchor and caret together (programmatic selection,
    /// the entry point the handles-follow contract uses).
    pub fn set_selection(&mut self, anchor: usize, cursor: usize) {
        self.core.set_selection(anchor, cursor);
    }

    /// Sets anchor, caret, and affinity together.
    pub fn set_selection_with_affinity(
        &mut self,
        anchor: usize,
        cursor: usize,
        affinity: TextAffinity,
    ) {
        self.core
            .set_selection_with_affinity(anchor, cursor, affinity);
    }

    /// Selects the whole value.
    pub fn select_all(&mut self) {
        self.core.select_all();
    }

    /// Clears the selection, leaving the caret in place.
    pub const fn clear_selection(&mut self) {
        self.core.clear_selection();
    }

    /// Extends the selection to `grapheme`: the anchor is the
    /// existing anchor, or the caret position before this call
    /// when no anchor is set (drag-select from a press).
    pub fn extend_selection_to_grapheme(&mut self, grapheme: usize, affinity: TextAffinity) {
        let anchor = self.core.anchor().unwrap_or_else(|| self.core.cursor());
        self.core
            .set_selection_with_affinity(anchor, grapheme, affinity);
    }

    /// Selects the word at `grapheme` (double-press).
    pub fn select_word_at(&mut self, grapheme: usize) {
        self.core.select_word_at(grapheme, false);
    }

    /// Selects the paragraph at `grapheme` (triple-press).
    pub fn select_paragraph_at(&mut self, grapheme: usize) {
        self.core.select_paragraph_at(grapheme, false);
    }

    /// Moves one selection endpoint to `grapheme` (handle drag).
    ///
    /// The start handle re-anchors at the hit (clamped to the current
    /// end), the end handle moves the caret (clamped to the current
    /// start). Handles never cross in this simplified model — Flutter
    /// swaps handle roles on a cross; the clamp keeps the endpoints
    /// ordered instead.
    pub fn move_selection_endpoint(
        &mut self,
        side: SelectionHandleSide,
        grapheme: usize,
        affinity: TextAffinity,
    ) {
        let Some((start, end)) = self.core.selection_range() else {
            self.core.set_cursor_with_affinity(grapheme, affinity);
            return;
        };
        match side {
            SelectionHandleSide::Start => {
                let anchor = grapheme.min(end);
                self.core.set_selection_with_affinity(anchor, end, affinity);
            }
            SelectionHandleSide::End => {
                let focus = grapheme.max(start);
                self.core
                    .set_selection_with_affinity(start, focus, affinity);
            }
        }
    }

    /// Grapheme counts of the painted sections (the hit-test's
    /// segment map). Before the first paint sync the single core
    /// value is the only segment.
    fn painted_segment_counts(&self) -> Vec<usize> {
        if self.painted_segments.is_empty() {
            return vec![self.core.grapheme_len()];
        }
        self.painted_segments
            .iter()
            .map(|segment| grapheme_count(segment))
            .collect()
    }

    /// Sums the grapheme counts of the painted sections (the hit
    /// test's document length, maxed with the core length by the
    /// caller).
    fn painted_segments_grapheme_total(&self) -> usize {
        self.painted_segments
            .iter()
            .map(|segment| grapheme_count(segment))
            .sum()
    }
}

/// Despawns the owner's toolbar portal when its state is removed
/// or its entity despawns (issue #44).
///
/// The portal is a sibling of the text under the shared parent, so
/// the hierarchy alone never takes it along. `try_despawn` keeps the
/// parent-cascade and toolbar-first orders (portal already gone)
/// harmless no-ops.
fn despawn_selectable_toolbar(mut world: DeferredWorld, context: HookContext) {
    let Some(portal) = world
        .get::<SelectableTextState>(context.entity)
        .and_then(|state| state.toolbar_entity)
    else {
        return;
    };
    world.commands().entity(portal).try_despawn();
}

/// Emitted on the selectable-text owner when a copy is requested
/// while no `Clipboard` resource is installed (WP-11: "Copy über
/// Clipboard wenn vorhanden sonst Event").
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct SelectableTextCopyRequested {
    /// Owner root the copy was requested from.
    pub entity: Entity,
    /// Selected text the host should place on its clipboard.
    pub text: String,
}

/// Copies the state's selection through `clipboard` when present.
///
/// Returns `true` only when the text was written. Policy refusals
/// (no selection, interactive selection off) and clipboard write
/// failures return `false` with the selection kept; a missing
/// clipboard resource also returns `false` so the caller can fall
/// back to [`SelectableTextCopyRequested`].
pub fn copy_selectable_selection(
    state: &SelectableTextState,
    clipboard: Option<&mut Clipboard>,
) -> bool {
    if !state.can_copy() {
        return false;
    }
    let Some(clipboard) = clipboard else {
        return false;
    };
    let text = state.selected_text();
    match clipboard.set_text(&text) {
        Ok(()) => true,
        Err(error) => {
            bevy::log::warn!("UiSelectableText: clipboard copy failed: {error}");
            false
        }
    }
}

/// One action of the built-in anchored toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SelectableTextToolbarAction {
    /// Copies the selection (clipboard, else a
    /// [`SelectableTextCopyRequested`] event on the owner).
    Copy,
    /// Selects the whole value.
    SelectAll,
}

/// Marks one button of the built-in anchored toolbar.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectableTextToolbarButton {
    /// Owner root whose selection the button acts on.
    pub owner: Entity,
    /// Action performed by this button.
    pub action: SelectableTextToolbarAction,
}

/// Links the built-in toolbar portal to its selectable-text owner
/// (the portal is the sync's open/close switch).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectableTextToolbarPortal {
    /// Owner root the portal is anchored to.
    pub owner: Entity,
}

/// Builder for Flutter's `SelectableText` (single-text case; see
/// the module docs for the deliberate simplifications).
///
/// The builder wraps a [`UiText`]: text styling (`size`, `color`,
/// `font`, `align`, `soft_wrap`, `line_height`) delegates to it, and
/// `Styled` targets the text node's style exactly like `UiText`.
///
/// The spawned tree is an unstyled wrapper root carrying
/// [`SelectableTextState`], observers, handles, caret, and toolbar
/// portal, with the Bevy `Text` entity as its child.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags mirror Flutter SelectableText options (showCursor, enableInteractiveSelection) plus WP-11 handle/toolbar opt-ins"
)]
pub struct UiSelectableText {
    inner: UiText,
    show_cursor: bool,
    cursor_width: f32,
    selection_color: Color,
    handles_enabled: bool,
    toolbar_enabled: bool,
    interactive_selection: bool,
}

impl UiSelectableText {
    /// Creates a selectable text with Flutter's defaults
    /// (`show_cursor = false`, `cursor_width = 2.0`,
    /// `enableInteractiveSelection = true`,
    /// `selectable_text.dart:173-190`).
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            inner: UiText::new(text),
            show_cursor: false,
            cursor_width: 2.0,
            selection_color: DEFAULT_SELECTABLE_SELECTION_COLOR,
            handles_enabled: true,
            toolbar_enabled: false,
            interactive_selection: true,
        }
    }

    /// Replaces the wrapped [`UiText`] wholesale (styling entry
    /// point for hosts that already built one). Authored spans and
    /// limits on it are not carried (see the module docs).
    #[must_use]
    pub fn ui_text(mut self, inner: UiText) -> Self {
        self.inner = inner;
        self
    }

    /// Sets the text content.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.inner.text = text.into();
        self
    }

    /// Runs `apply` over the wrapped [`UiText`] (shared delegation
    /// for the styling setters below).
    fn delegate(mut self, apply: impl FnOnce(UiText) -> UiText) -> Self {
        let placeholder = UiText::new(String::new());
        let inner = std::mem::replace(&mut self.inner, placeholder);
        self.inner = apply(inner);
        self
    }

    /// Sets the font size in logical pixels (delegates to `UiText`).
    #[must_use]
    pub fn size(self, font_size: f32) -> Self {
        self.delegate(|inner| inner.size(font_size))
    }

    /// Sets the text fill (and initial caret) color.
    #[must_use]
    pub fn color(self, color: Color) -> Self {
        self.delegate(|inner| inner.color(color))
    }

    /// Sets the horizontal alignment.
    #[must_use]
    pub fn align(self, align: super::UiTextAlign) -> Self {
        self.delegate(|inner| inner.align(align))
    }

    /// Enables or disables soft wrapping.
    ///
    /// Delegates to `UiText`, so the value counts as explicit for the
    /// default-style inheritance exactly like a direct
    /// `UiText::soft_wrap` call.
    #[must_use]
    pub fn soft_wrap(self, soft_wrap: bool) -> Self {
        self.delegate(|inner| inner.soft_wrap(soft_wrap))
    }

    /// Whether a caret paints at the selection extent
    /// (`showCursor`, default `false`).
    #[must_use]
    pub const fn show_cursor(mut self, show: bool) -> Self {
        self.show_cursor = show;
        self
    }

    /// Sets the caret width (`cursorWidth`, default `2.0`);
    /// non-finite or negative values keep the current width.
    #[must_use]
    pub const fn cursor_width(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.cursor_width = width;
        }
        self
    }

    /// Sets the selection highlight color.
    #[must_use]
    pub const fn selection_color(mut self, color: Color) -> Self {
        self.selection_color = color;
        self
    }

    /// Enables the start/end handle knobs (default `true`); they
    /// show while a selection is active.
    #[must_use]
    pub const fn selection_handles(mut self, enabled: bool) -> Self {
        self.handles_enabled = enabled;
        self
    }

    /// Enables the portal-anchored selection toolbar (default
    /// `false`): a Copy / Select-all pill spawning above the text
    /// block while a selection is active, policy-filtered.
    #[must_use]
    pub const fn selection_toolbar(mut self, enabled: bool) -> Self {
        self.toolbar_enabled = enabled;
        self
    }

    /// Sets `enableInteractiveSelection` (default `true`): when
    /// `false`, pointer gestures cannot select and the toolbar
    /// never opens (programmatic selection still works).
    #[must_use]
    pub const fn interactive_selection(mut self, enabled: bool) -> Self {
        self.interactive_selection = enabled;
        self
    }
}

impl Styled for UiSelectableText {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.inner.style
    }
}

impl IntoUiElement for UiSelectableText {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let root = commands.spawn(Node::default()).id();
        if let Some(parent) = parent {
            commands.entity(root).insert(ChildOf(parent));
        }
        let mut inner = self.inner;
        // Single-section simplification (module docs): the paint
        // sync owns the sections, so authored spans are dropped and
        // limits enforcement (which rewrites the same `Text`
        // string) is stripped after spawn.
        inner.spans.clear();
        let value = inner.text.clone();
        let caret_color = inner.color;
        let base_font_size = inner.font_size.max(0.0);
        let text_entity = inner.spawn_into(commands, Some(root));
        // Strip any spawn-time limits and mark the entity suppressed
        // so the default-style sync does not re-register inherited
        // limits on a live ancestor change either (the paint sync
        // owns this entity's sections; see the module docs).
        commands
            .entity(text_entity)
            .insert(UiTextLimitsSuppressed)
            .remove::<UiTextLimits>()
            .remove::<UiTextTruncationState>();

        let mut state = SelectableTextState::new(value);
        state.text_entity = text_entity;
        state.show_cursor = self.show_cursor;
        state.cursor_width = self.cursor_width;
        state.selection_color = self.selection_color;
        state.interactive_selection = self.interactive_selection;
        state.handles_enabled = self.handles_enabled;
        state.toolbar_enabled = self.toolbar_enabled;

        if self.handles_enabled {
            state.handle_entities = Some(spawn_selection_handles(commands, root, root));
        }
        let caret_entity = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(self.cursor_width),
                    height: Val::Px(base_font_size),
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    ..Node::default()
                },
                BackgroundColor(caret_color),
                Visibility::Hidden,
                Pickable::IGNORE,
                ChildOf(root),
            ))
            .id();
        state.caret_entity = Some(caret_entity);

        if self.toolbar_enabled {
            state.toolbar_entity = Some(spawn_selectable_toolbar(
                commands,
                parent,
                root,
                state.selection_policy(),
            ));
        }

        commands
            .entity(root)
            .insert((state, PickingInteraction::default()));
        commands
            .entity(root)
            .observe(on_selectable_pointer_press)
            .observe(on_selectable_pointer_drag);
        root
    }
}

/// Spawns the anchored toolbar portal for one owner: an
/// `OverlayPortal` above the text block (`Above` + `gap`) holding
/// policy-filtered Copy / Select-all buttons.
///
/// The portal parents under the owner's parent (never under the
/// text entity, whose children must be spans), so the foundation
/// portal positioning resolves it against the owner rect.
fn spawn_selectable_toolbar(
    commands: &mut Commands,
    parent: Option<Entity>,
    owner: Entity,
    policy: TextSelectionPolicy,
) -> Entity {
    let placement = OverlayAnchorPlacement {
        side: crate::AnchorSide::Above,
        align: crate::AnchorAlign::Center,
        offset: Vec2::new(0.0, -SELECTABLE_TEXT_TOOLBAR_GAP_DP),
    };
    let mut portal = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            height: Val::Px(36.0),
            padding: UiRect::axes(Val::Px(4.0), Val::Px(0.0)),
            border_radius: BorderRadius::all(Val::Px(18.0)),
            ..Node::default()
        },
        BackgroundColor(SELECTABLE_TEXT_TOOLBAR_SURFACE_COLOR),
        OverlayPortal {
            anchor: Some(owner),
            anchor_placement: Some(placement),
            dismiss_on_scrim: false,
            dismiss_on_escape: false,
            open: false,
            maintain_state: true,
        },
        SelectableTextToolbarPortal { owner },
        OverlayRootViewport,
        OverlayFlipToFit::new(SELECTABLE_TEXT_TOOLBAR_GAP_DP),
        GlobalZIndex(SELECTION_TOOLBAR_Z_INDEX),
        OverrideClip,
    ));
    if let Some(parent) = parent {
        portal.insert(ChildOf(parent));
    }
    let portal_entity = portal.id();
    let mut actions: Vec<SelectableTextToolbarAction> = Vec::new();
    if policy.can_copy {
        actions.push(SelectableTextToolbarAction::Copy);
    }
    if policy.can_select_all {
        actions.push(SelectableTextToolbarAction::SelectAll);
    }
    commands.entity(portal_entity).with_children(|row| {
        for action in actions {
            let label = match action {
                SelectableTextToolbarAction::Copy => "Copy",
                SelectableTextToolbarAction::SelectAll => "Select all",
            };
            let mut button = row.spawn((
                SelectableTextToolbarButton { owner, action },
                UiWidgetButton,
                PickingInteraction::default(),
                Node {
                    height: Val::Px(36.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(0.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
            ));
            button.observe(on_selectable_toolbar_activate);
            button.with_children(|label_entity| {
                label_entity.spawn((
                    Text::new(label),
                    TextFont::from_font_size(14.0),
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ));
            });
        }
    });
    portal_entity
}

/// Laid-out texts of the selectable owners, for the pointer hit tests
/// of the press, drag, and handle observers.
#[derive(SystemParam)]
pub(super) struct SelectableTextLayouts<'w, 's> {
    texts: Query<
        'w,
        's,
        (
            &'static TextLayoutInfo,
            &'static ComputedNode,
            &'static UiGlobalTransform,
        ),
    >,
    space: PointerSpace<'w>,
}

impl SelectableTextLayouts<'_, '_> {
    /// Resolves the grapheme under a pointer `position` in the text of
    /// `owner`; `None` before the first layout pass.
    pub(super) fn hit(
        &self,
        owner: Entity,
        state: &SelectableTextState,
        position: Vec2,
    ) -> Option<TextGlyphHit> {
        let (layout, computed, transform) =
            self.texts.get(resolved_text_entity(owner, state)).ok()?;
        grapheme_hit_at_pointer(
            self.space.to_physical(position, computed),
            layout,
            computed,
            transform,
            &state.painted_segment_counts(),
            state
                .painted_segments_grapheme_total()
                .max(state.core.grapheme_len()),
            state.core.grapheme_len(),
        )
    }
}

/// Press observer: places the caret under the pointer, or selects
/// the word/paragraph on a double/triple press.
///
/// Matches Flutter `editable_text.dart:1668-1678` and
/// `text_selection.dart:2958-2970, 3083`. Presses landing on a
/// selection handle belong to the handle drag that follows.
fn on_selectable_pointer_press(
    press: On<PointerPress>,
    mut states: Query<&mut SelectableTextState>,
    layouts: SelectableTextLayouts,
    handles: Query<&SelectionHandle>,
) {
    if press.button != PointerButton::Primary
        || is_selection_handle(press.original_event_target(), &handles)
    {
        return;
    }
    let owner = press.entity;
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if !state.can_select() {
            return;
        }
        layouts.hit(owner, state, press.pointer.position)
    };
    let Some(hit) = hit else {
        return;
    };
    if let Ok(mut state) = states.get_mut(owner) {
        if press.count >= 3 {
            state.select_paragraph_at(hit.grapheme);
        } else if press.count >= 2 {
            state.select_word_at(hit.grapheme);
        } else {
            state.set_cursor_with_affinity(hit.grapheme, hit.affinity);
        }
    }
}

/// Drag observer: extends the selection from the press anchor to
/// the pointer.
///
/// Handle drags are excluded: they move one endpoint through their
/// own observer and must not also extend the selection.
fn on_selectable_pointer_drag(
    drag: On<PointerDrag>,
    mut states: Query<&mut SelectableTextState>,
    layouts: SelectableTextLayouts,
    handles: Query<&SelectionHandle>,
) {
    if is_selection_handle(drag.original_event_target(), &handles) {
        return;
    }
    let owner = drag.entity;
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if !state.can_select() {
            return;
        }
        layouts.hit(owner, state, drag.pointer.position)
    };
    let Some(hit) = hit else {
        return;
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.extend_selection_to_grapheme(hit.grapheme, hit.affinity);
    }
}

/// Toolbar button activation: Copy writes the clipboard resource
/// when installed, else emits [`SelectableTextCopyRequested`] on
/// the owner; Select-all selects the whole value.
fn on_selectable_toolbar_activate(
    activate: On<Activate>,
    buttons: Query<&SelectableTextToolbarButton>,
    mut states: Query<&mut SelectableTextState>,
    mut clipboard: Option<ResMut<Clipboard>>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let (owner, action) = (button.owner, button.action);
    match action {
        SelectableTextToolbarAction::Copy => {
            let has_clipboard = clipboard.is_some();
            let copied = states
                .get(owner)
                .is_ok_and(|state| copy_selectable_selection(state, clipboard.as_deref_mut()));
            if !copied
                && !has_clipboard
                && let Ok(state) = states.get(owner)
                && state.can_copy()
            {
                let text = state.selected_text();
                commands.trigger(SelectableTextCopyRequested {
                    entity: owner,
                    text,
                });
            }
        }
        SelectableTextToolbarAction::SelectAll => {
            if let Ok(mut state) = states.get_mut(owner)
                && state.selection_policy().can_select_all
            {
                state.select_all();
            }
        }
    }
}

/// The sections the paint sync writes for `state`: the whole value
/// when collapsed, else before / selected / after (empty sections
/// stay in the vector so indices keep their meaning).
fn paint_segments(state: &SelectableTextState) -> Vec<String> {
    let text = state.core.value();
    let Some((start, end)) = state.core.selection_range() else {
        return vec![text.to_owned()];
    };
    let start_byte = state.core.byte_index_of_grapheme(start);
    let end_byte = state.core.byte_index_of_grapheme(end);
    let (before, rest) = text.split_at(start_byte.min(text.len()));
    let (selected, after) = rest.split_at(end_byte.saturating_sub(start_byte).min(rest.len()));
    vec![before.to_owned(), selected.to_owned(), after.to_owned()]
}

/// Rewrites each owner's text sections on selection, value, or
/// selection-colour change.
///
/// Span children carry the base-style/scaler markers, so theme and
/// text-scale changes reach them without a repaint. The root `Text`
/// carries the before-section; up to two `TextSpan` children carry
/// the selected (highlighted) and after-sections, inheriting the root
/// font/colour/base markers so the scaler and default-style syncs
/// keep them live.
///
/// Registered by `UiFoundationPlugin` (WP-11).
pub fn sync_selectable_text_paint_system(
    mut commands: Commands,
    mut owners: Query<(Entity, &mut SelectableTextState), Changed<SelectableTextState>>,
    mut texts: Query<(
        &mut Text,
        Option<&TextFont>,
        Option<&TextColor>,
        Option<&UiTextBaseFontSize>,
        Option<&UiTextBaseStyle>,
        Option<&TextBackgroundColor>,
    )>,
) {
    for (owner, mut state) in &mut owners {
        let segments = paint_segments(&state);
        if segments == state.painted_segments
            && state.selection_color == state.painted_selection_color
        {
            continue;
        }
        let text_entity = if state.text_entity == Entity::PLACEHOLDER {
            owner
        } else {
            state.text_entity
        };
        // Snapshot the root style for the span children before
        // rewriting anything.
        let (font, color, base_font_size, base_style, background) = match texts.get(text_entity) {
            Ok((_, font, color, base, style, background)) => (
                font.cloned(),
                color.map_or(Color::WHITE, |color| color.0),
                base.copied(),
                style.cloned(),
                background.map(|background| background.0),
            ),
            Err(_) => continue,
        };
        for entity in state.paint_entities.drain(..) {
            commands.entity(entity).despawn();
        }
        if let Ok((mut text, ..)) = texts.get_mut(text_entity) {
            let first = segments.first().cloned().unwrap_or_default();
            if text.0 != first {
                text.0 = first;
            }
        }
        let Some(font) = font else {
            state.painted_segments = segments;
            state.painted_selection_color = state.selection_color;
            continue;
        };
        for (index, segment) in segments.iter().enumerate().skip(1) {
            if segment.is_empty() {
                continue;
            }
            let mut span = commands.spawn((
                TextSpan::new(segment.clone()),
                font.clone(),
                TextColor(color),
                ChildOf(text_entity),
                Pickable::IGNORE,
            ));
            if let Some(base) = base_font_size {
                span.insert(base);
            }
            if let Some(style) = &base_style {
                // The selected span's base style carries the
                // highlight as its background, so the live
                // default-style sync re-applies it instead of
                // resolving the span to "no background" and
                // removing the highlight component.
                let style = if index == 1 {
                    UiTextBaseStyle {
                        background_color: Some(state.selection_color),
                        ..style.clone()
                    }
                } else {
                    style.clone()
                };
                span.insert(style);
            }
            let span_background = if index == 1 {
                Some(TextBackgroundColor(state.selection_color))
            } else {
                background.map(TextBackgroundColor)
            };
            if let Some(span_background) = span_background {
                span.insert(span_background);
            }
            state.paint_entities.push(span.id());
        }
        state.painted_segments = segments;
        state.painted_selection_color = state.selection_color;
    }
}

/// Per-owner geometry snapshot for the position sync, collected
/// before the mutable handle/caret queries borrow the world.
struct SelectableGeometry {
    owner: Entity,
    start: Option<super::selection_handles::SelectionHandlePosition>,
    end: Option<super::selection_handles::SelectionHandlePosition>,
    caret: Option<super::selection_handles::SelectionHandlePosition>,
    show_caret: bool,
    /// Interactive selection is accepted and a selection is active
    /// (drives handle visibility and the toolbar open state).
    selection_active: bool,
    cursor_width: f32,
    caret_entity: Option<Entity>,
}

/// Builds one owner's geometry snapshot from its shaped layout
/// (WP-7 metrics first, the glyph fallback otherwise).
fn selectable_geometry(
    owner: Entity,
    state: &SelectableTextState,
    layouts: &Query<(Entity, Option<&TextLayoutInfo>, Option<&ComputedTextBlock>)>,
) -> SelectableGeometry {
    let text_entity = resolved_text_entity(owner, state);
    let entry = layouts.get(text_entity).ok();
    let (layout, block) = match entry {
        Some((_, layout, block)) => (layout, block),
        None => (None, None),
    };
    let metrics = block
        .and_then(|block| TextLayoutMetrics::from_computed_text_block(block, state.text()))
        .map(|metrics| match layout {
            Some(layout) => metrics.aligned_to(layout),
            None => metrics,
        });
    let total = state.grapheme_len();
    let selection = state.selection_range();
    let endpoint = |grapheme: usize, affinity: TextAffinity| {
        selection_handle_position(metrics.as_ref(), layout, grapheme, affinity, total)
    };
    let start_pos = selection.map(|(start, _)| endpoint(start, TextAffinity::Downstream));
    let end_pos = selection.map(|(_, end)| endpoint(end, TextAffinity::Upstream));
    let caret_pos = endpoint(state.cursor(), state.caret_affinity());
    SelectableGeometry {
        owner,
        start: start_pos.flatten(),
        end: end_pos.flatten(),
        caret: caret_pos,
        show_caret: state.show_cursor && state.can_select(),
        selection_active: state.can_select() && selection.is_some(),
        cursor_width: state.cursor_width,
        caret_entity: state.caret_entity,
    }
}

/// Shows and positions each handle knob at its selection endpoint.
/// Knobs whose owner did not trigger this frame are left alone:
/// their endpoint cannot have moved since they were last placed.
fn position_selection_handles(
    mut handles: Query<(&SelectionHandle, &mut Node, &mut Visibility)>,
    geometry: &HashMap<Entity, &SelectableGeometry>,
) {
    for (handle, mut node, mut visibility) in &mut handles {
        let Some(entry) = geometry.get(&handle.owner) else {
            continue;
        };
        let position = match handle.side {
            SelectionHandleSide::Start => entry.start,
            SelectionHandleSide::End => entry.end,
        };
        let visible = position.is_some() && entry.selection_active;
        let next = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        let Some(position) = position.filter(|_| visible) else {
            continue;
        };
        let (left, top) =
            selection_handle_insets(position, super::selection_handles::SELECTION_HANDLE_SIZE_DP);
        if node.left != Val::Px(left) {
            node.left = Val::Px(left);
        }
        if node.top != Val::Px(top) {
            node.top = Val::Px(top);
        }
    }
}

/// Shows and positions each spawned caret node (only while the
/// owner's `show_cursor` is set).
///
/// The node is looked up directly by the entity the owner spawned it
/// as — no scan over unrelated UI nodes.
fn position_selectable_caret(
    mut carets: Query<(&mut Node, &mut Visibility), bevy::ecs::query::Without<SelectionHandle>>,
    geometry: &[SelectableGeometry],
) {
    for entry in geometry {
        let Some(caret) = entry.caret_entity else {
            continue;
        };
        let Ok((mut node, mut visibility)) = carets.get_mut(caret) else {
            continue;
        };
        let visible = entry.show_caret && entry.caret.is_some();
        let next = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        let Some(position) = entry.caret.filter(|_| visible) else {
            continue;
        };
        if node.width != Val::Px(entry.cursor_width) {
            node.width = Val::Px(entry.cursor_width);
        }
        if position.height > 0.0 && node.height != Val::Px(position.height) {
            node.height = Val::Px(position.height);
        }
        if node.left != Val::Px(position.x) {
            node.left = Val::Px(position.x);
        }
        if node.top != Val::Px(position.y) {
            node.top = Val::Px(position.y);
        }
    }
}

/// Positions handles/caret from the shaped layout.
///
/// WP-7 metrics first, glyph fallback otherwise; the anchored
/// toolbar toggles open while a selection is active. Registered by
/// `UiFoundationPlugin` (WP-11) right after the paint sync.
///
/// Only owners whose [`SelectableTextState`] changed, whose text
/// layout reshaped (a reshape lands a frame after the state change
/// that caused it, and a removed layout hides the caret/handles),
/// or whose handle/toolbar-portal marker changed get fresh
/// geometry; every other owner's knobs are already placed.
pub fn sync_selectable_text_position_system(
    owners: Query<(Entity, &SelectableTextState)>,
    changed_states: Query<(), Changed<SelectableTextState>>,
    layouts: Query<(Entity, Option<&TextLayoutInfo>, Option<&ComputedTextBlock>)>,
    changed_layouts: Query<(), Or<(Changed<TextLayoutInfo>, Changed<ComputedTextBlock>)>>,
    mut removed_layouts: RemovedComponents<TextLayoutInfo>,
    mut removed_blocks: RemovedComponents<ComputedTextBlock>,
    changed_handles: Query<&SelectionHandle, Changed<SelectionHandle>>,
    changed_portals: Query<&SelectableTextToolbarPortal, Changed<SelectableTextToolbarPortal>>,
    mut handles: Query<(&SelectionHandle, &mut Node, &mut Visibility)>,
    mut carets: Query<(&mut Node, &mut Visibility), bevy::ecs::query::Without<SelectionHandle>>,
    mut portals: Query<(&SelectableTextToolbarPortal, &mut OverlayPortal)>,
) {
    let lost_layouts: Vec<Entity> = removed_layouts
        .read()
        .chain(removed_blocks.read())
        .collect();
    let mut extra_owners: Vec<Entity> = changed_handles.iter().map(|handle| handle.owner).collect();
    extra_owners.extend(changed_portals.iter().map(|portal| portal.owner));

    // Collect per-owner geometry first so the mutable handle/caret
    // queries never borrow across the owner reads.
    let mut geometry: Vec<SelectableGeometry> = Vec::new();
    for (owner, state) in &owners {
        let text_entity = resolved_text_entity(owner, state);
        if !changed_states.contains(owner)
            && !changed_layouts.contains(text_entity)
            && !lost_layouts.contains(&text_entity)
            && !extra_owners.contains(&owner)
        {
            continue;
        }
        geometry.push(selectable_geometry(owner, state, &layouts));
    }
    if geometry.is_empty() {
        return;
    }
    let by_owner: HashMap<Entity, &SelectableGeometry> =
        geometry.iter().map(|entry| (entry.owner, entry)).collect();
    position_selection_handles(handles.reborrow(), &by_owner);
    position_selectable_caret(carets.reborrow(), &geometry);
    for (link, mut portal) in &mut portals {
        let Some(entry) = by_owner.get(&link.owner) else {
            continue;
        };
        if portal.open != entry.selection_active {
            portal.open = entry.selection_active;
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::bool_assert_comparison,
        clippy::clone_on_ref_ptr,
        clippy::expect_used,
        clippy::float_cmp_const,
        clippy::panic,
        clippy::suboptimal_flops,
        clippy::unwrap_used,
        reason = "assertions on just-spawned fixture entities"
    )]

    use super::{
        SELECTABLE_TEXT_TOOLBAR_GAP_DP, SelectableTextCopyRequested, SelectableTextState,
        UiSelectableText, copy_selectable_selection,
    };
    use crate::AnchorSide;
    use crate::core::IntoUiElement;
    use crate::display::selection_handles::SelectionHandle;
    use crate::input::OverlayPortal;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::clipboard::Clipboard;
    use bevy::ecs::entity::Entity;
    use bevy::math::{Rect, Vec2};
    use bevy::picking::backend::HitData;
    use bevy::picking::events::{Pointer, PointerDrag, PointerPress};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::{MinimalPlugins, Visibility};
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::widget::Text;
    use bevy::ui::{ComputedNode, Node, UiGlobalTransform, Val};
    use bevy::ui_widgets::Activate;
    use std::sync::{Arc, Mutex};

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::UiFoundationPlugin);
        app
    }

    fn spawn_selectable(app: &mut App, builder: UiSelectableText) -> Entity {
        let root = {
            let mut commands = app.world_mut().commands();
            builder.spawn_into(&mut commands, None)
        };
        app.world_mut().flush();
        root
    }

    fn owner_state(app: &App, root: Entity) -> SelectableTextState {
        app.world()
            .get::<SelectableTextState>(root)
            .unwrap()
            .clone()
    }

    /// Synthetic 11-glyph layout for "hello world" (centres at
    /// 5/15/.../105 in a 110x20 box, the Md3 fixture shape), inserted
    /// on the owner's text entity.
    fn insert_line_layout(app: &mut App, root: Entity) {
        insert_scaled_line_layout(app, root, 1.0);
    }

    /// [`insert_line_layout`] in a window with the scale factor `scale`:
    /// layout, node, and transform are in physical pixels.
    fn insert_scaled_line_layout(app: &mut App, root: Entity, scale: f32) {
        let text_entity = owner_state(app, root).text_entity();
        let layout = TextLayoutInfo {
            scale_factor: scale,
            glyphs: (0..11)
                .map(|index| PositionedGlyph {
                    position: Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) * 10.0, 10.0)
                        * scale,
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 20.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                })
                .collect(),
            size: Vec2::new(110.0, 20.0) * scale,
            ..TextLayoutInfo::default()
        };
        let computed = ComputedNode {
            size: Vec2::new(110.0, 20.0) * scale,
            content_size: Vec2::new(110.0, 20.0) * scale,
            inverse_scale_factor: 1.0 / scale,
            ..ComputedNode::default()
        };
        app.world_mut().entity_mut(text_entity).insert((
            layout,
            computed,
            UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0) * scale),
        ));
    }

    fn pointer(position: Vec2) -> Pointer {
        Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position,
            },
        )
    }

    fn press(app: &mut App, owner: Entity, position: Vec2, count: u8) {
        app.world_mut().trigger(PointerPress {
            entity: owner,
            pointer: pointer(position),
            button: PointerButton::Primary,
            hit: HitData::new(owner, 0.0, None, None),
            count,
        });
    }

    fn drag(app: &mut App, owner: Entity, position: Vec2) {
        app.world_mut().trigger(PointerDrag {
            entity: owner,
            pointer: pointer(position),
            button: PointerButton::Primary,
            distance: Vec2::ZERO,
            delta: Vec2::ZERO,
        });
    }

    fn handle_entities(app: &mut App, root: Entity) -> Vec<(Entity, crate::SelectionHandleSide)> {
        let mut query = app.world_mut().query::<(Entity, &SelectionHandle)>();
        query
            .iter(app.world())
            .filter(|(_, handle)| handle.owner == root)
            .map(|(entity, handle)| (entity, handle.side))
            .collect()
    }

    // WP-11/M01 (Flutter `material/selectable_text.dart:173,182,190`):
    // defaults paint no caret, cursor width 2.0, interactive on.
    #[test]
    fn defaults_match_flutter_selectable_text() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        let state = owner_state(&app, root);
        assert!(!state.show_cursor, "showCursor defaults to false");
        assert_eq!(state.cursor_width, 2.0, "cursorWidth defaults to 2.0");
        assert!(
            state.can_select(),
            "enableInteractiveSelection defaults to true"
        );
        assert_eq!(state.text(), "hello world");
        let text_entity = state.text_entity();
        assert_eq!(
            app.world().get::<Text>(text_entity).unwrap().0,
            "hello world",
            "the Bevy Text entity carries the value"
        );
        app.update();
        // The caret node stays hidden by default.
        let caret = owner_state(&app, root).caret_entity.expect("caret spawned");
        assert_eq!(
            app.world().get::<Visibility>(caret),
            Some(&Visibility::Hidden),
            "no caret paints while show_cursor is false"
        );
    }

    /// Pointer positions are logical window pixels, the text layout is
    /// physical (issue #134).
    #[test]
    fn press_and_drag_hit_the_pointed_character_on_hidpi() {
        for scale in [1.25, 2.0] {
            let mut app = test_app();
            let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
            insert_scaled_line_layout(&mut app, root, scale);

            press(&mut app, root, Vec2::new(65.0, 10.0), 1);
            assert_eq!(owner_state(&app, root).cursor(), 6, "scale factor {scale}");
            drag(&mut app, root, Vec2::new(25.0, 10.0));
            assert_eq!(
                owner_state(&app, root).selection_range(),
                Some((2, 6)),
                "scale factor {scale}"
            );
        }
    }

    // WP-11/M01 pointer parity (Flutter `editable_text.dart:1668-1678`,
    // `text_selection.dart:2958-2970,3083`): press places the caret,
    // drag extends, double/triple press select word/paragraph.
    #[test]
    fn press_drag_and_word_paragraph_selection() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        insert_line_layout(&mut app, root);

        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        assert_eq!(
            owner_state(&app, root).cursor(),
            6,
            "press places the caret"
        );

        drag(&mut app, root, Vec2::new(25.0, 10.0));
        let state = owner_state(&app, root);
        assert_eq!(state.selection_range(), Some((2, 6)));
        assert_eq!(state.selected_text(), "llo ");

        press(&mut app, root, Vec2::new(95.0, 10.0), 2);
        assert_eq!(
            owner_state(&app, root).selected_text(),
            "world",
            "double press selects the word"
        );

        press(&mut app, root, Vec2::new(55.0, 10.0), 3);
        assert_eq!(
            owner_state(&app, root).selection_range(),
            Some((0, 11)),
            "triple press selects the paragraph"
        );
    }

    // WP-11/M01 paint: the selection rewrites into before/selected/
    // after sections (root Text + highlighted span + after span).
    #[test]
    fn selection_paints_as_highlighted_span_sections() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        app.update();

        let text_entity = owner_state(&app, root).text_entity();
        assert_eq!(app.world().get::<Text>(text_entity).unwrap().0, "he");
        let mut spans: Vec<String> = Vec::new();
        let mut highlighted = 0_usize;
        {
            let mut query = app.world_mut().query::<(
                &bevy::text::TextSpan,
                Option<&bevy::text::TextBackgroundColor>,
            )>();
            for (span, background) in query.iter(app.world()) {
                spans.push(span.0.clone());
                if background.is_some() {
                    highlighted += 1;
                }
            }
        }
        assert_eq!(spans.len(), 2);
        assert!(
            spans.contains(&"llo ".to_owned()),
            "selected section paints as a span"
        );
        assert!(
            spans.contains(&"world".to_owned()),
            "after section paints as a span"
        );
        assert_eq!(highlighted, 1, "only the selected span is highlighted");
    }

    // WP-11/M01 copy: with a Clipboard resource the toolbar writes
    // the selection into it.
    #[test]
    fn toolbar_copy_writes_the_clipboard_resource() {
        let mut app = test_app();
        app.insert_resource(Clipboard::default());
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").selection_toolbar(true),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        app.update();

        let mut query = app
            .world_mut()
            .query::<(Entity, &super::SelectableTextToolbarButton)>();
        let copy_button = query
            .iter(app.world())
            .find(|(_, button)| button.action == super::SelectableTextToolbarAction::Copy)
            .map(|(entity, _)| entity)
            .expect("copy button spawned");
        app.world_mut().trigger(Activate {
            entity: copy_button,
        });
        app.update();
        let mut clipboard = app.world_mut().resource_mut::<Clipboard>();
        let mut read = clipboard.fetch_text();
        let text = match read.poll_result() {
            Some(Ok(text)) => text,
            _ => String::new(),
        };
        assert_eq!(text, "llo ", "the selection lands on the clipboard");
    }

    // WP-11/M01 copy fallback: without a Clipboard resource the
    // toolbar emits SelectableTextCopyRequested on the owner.
    #[test]
    fn toolbar_copy_without_clipboard_emits_the_request_event() {
        let mut app = test_app();
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        app.add_observer(
            move |event: bevy::ecs::observer::On<SelectableTextCopyRequested>| {
                sink.lock().expect("lock").push(event.text.clone());
            },
        );
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").selection_toolbar(true),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));

        let mut query = app
            .world_mut()
            .query::<(Entity, &super::SelectableTextToolbarButton)>();
        let copy_button = query
            .iter(app.world())
            .find(|(_, button)| button.action == super::SelectableTextToolbarAction::Copy)
            .map(|(entity, _)| entity)
            .expect("copy button spawned");
        app.world_mut().trigger(Activate {
            entity: copy_button,
        });
        app.update();
        assert_eq!(
            seen.lock().expect("lock").as_slice(),
            ["llo "],
            "the host receives the selected text through the event"
        );
    }

    // WP-11/M02: handles follow programmatic selection changes and
    // hide again when the selection collapses.
    #[test]
    fn handles_follow_programmatic_selection_and_hide_on_collapse() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        insert_line_layout(&mut app, root);
        let handles = handle_entities(&mut app, root);
        assert_eq!(handles.len(), 2, "start and end handles spawned");

        {
            let mut selected = app
                .world_mut()
                .get_mut::<SelectableTextState>(root)
                .unwrap();
            selected.set_selection(2, 6);
        }
        app.update();
        let node_of = |app: &App, entity: Entity| {
            let node = app.world().get::<Node>(entity).unwrap();
            (node.left, node.top)
        };
        let start_before = handles
            .iter()
            .find(|(_, side)| *side == crate::SelectionHandleSide::Start)
            .map(|(entity, _)| node_of(&app, *entity))
            .expect("start handle");
        let end_before = handles
            .iter()
            .find(|(_, side)| *side == crate::SelectionHandleSide::End)
            .map(|(entity, _)| node_of(&app, *entity))
            .expect("end handle");
        for (entity, _) in &handles {
            assert_eq!(
                app.world().get::<Visibility>(*entity),
                Some(&Visibility::Inherited),
                "handles show while a selection is active"
            );
        }
        // Val equality: start handle sits left of the end handle.
        let Val::Px(start_left) = start_before.0 else {
            panic!("px left");
        };
        let Val::Px(end_left) = end_before.0 else {
            panic!("px left");
        };
        assert!(
            start_left < end_left,
            "start handle precedes end handle (start={start_left}, end={end_left})"
        );

        {
            let mut selected = app
                .world_mut()
                .get_mut::<SelectableTextState>(root)
                .unwrap();
            selected.set_selection(0, 11);
        }
        app.update();
        let end_after = handles
            .iter()
            .find(|(_, side)| *side == crate::SelectionHandleSide::End)
            .map(|(entity, _)| node_of(&app, *entity))
            .expect("end handle");
        let Val::Px(end_after_left) = end_after.0 else {
            panic!("px left");
        };
        assert!(
            end_after_left > end_left,
            "end handle follows the new endpoint"
        );

        {
            let mut selected = app
                .world_mut()
                .get_mut::<SelectableTextState>(root)
                .unwrap();
            selected.clear_selection();
        }
        app.update();
        for (entity, _) in &handles {
            assert_eq!(
                app.world().get::<Visibility>(*entity),
                Some(&Visibility::Hidden),
                "handles hide when the selection collapses"
            );
        }
    }

    // WP-11/M02 drag (Flutter `widgets/text_selection.dart:2958-2970`):
    // dragging a handle moves only its own endpoint, never the
    // text-drag extension.
    #[test]
    fn handle_drag_moves_only_its_endpoint() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        assert_eq!(owner_state(&app, root).selection_range(), Some((2, 6)));

        let handles = handle_entities(&mut app, root);
        let end_handle = handles
            .iter()
            .find(|(_, side)| *side == crate::SelectionHandleSide::End)
            .map(|(entity, _)| *entity)
            .expect("end handle");
        drag(&mut app, end_handle, Vec2::new(85.0, 10.0));
        assert_eq!(
            owner_state(&app, root).selection_range(),
            Some((2, 8)),
            "the end handle extends the extent to the pointer grapheme"
        );

        let start_handle = handles
            .iter()
            .find(|(_, side)| *side == crate::SelectionHandleSide::Start)
            .map(|(entity, _)| *entity)
            .expect("start handle");
        drag(&mut app, start_handle, Vec2::new(35.0, 10.0));
        assert_eq!(
            owner_state(&app, root).selection_range(),
            Some((3, 8)),
            "the start handle re-anchors at the pointer grapheme"
        );
    }

    // WP-11/M02 detach: despawning the owner despawns its handles,
    // caret, and text child with it.
    #[test]
    fn despawning_the_owner_detaches_handles_caret_and_text() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        let state = owner_state(&app, root);
        let text_entity = state.text_entity();
        let caret = state.caret_entity.expect("caret spawned");
        let handles = handle_entities(&mut app, root);
        app.world_mut().despawn(root);
        app.update();
        assert!(app.world().get_entity(text_entity).is_err());
        assert!(app.world().get_entity(caret).is_err());
        for (entity, _) in handles {
            assert!(
                app.world().get_entity(entity).is_err(),
                "handles despawn with the owner"
            );
        }
    }

    // WP-11/M02 toolbar anchoring: the portal spawns above the
    // owner with the documented gap and opens only while a
    // selection is active.
    #[test]
    fn toolbar_portal_anchors_above_and_opens_with_selection() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").selection_toolbar(true),
        );
        let portal_entity = owner_state(&app, root)
            .toolbar_entity
            .expect("portal spawned");
        let portal = app.world().get::<OverlayPortal>(portal_entity).unwrap();
        assert_eq!(portal.anchor, Some(root));
        let placement = portal.anchor_placement.expect("anchor placement");
        assert_eq!(placement.side, AnchorSide::Above);
        assert_eq!(placement.offset.y, -SELECTABLE_TEXT_TOOLBAR_GAP_DP);
        assert!(!portal.open, "the toolbar starts closed");

        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        app.update();
        assert!(
            app.world()
                .get::<OverlayPortal>(portal_entity)
                .unwrap()
                .open,
            "the toolbar opens while a selection is active"
        );

        app.world_mut()
            .get_mut::<SelectableTextState>(root)
            .unwrap()
            .clear_selection();
        app.update();
        assert!(
            !app.world()
                .get::<OverlayPortal>(portal_entity)
                .unwrap()
                .open,
            "the toolbar closes when the selection collapses"
        );
    }

    // WP-11/M01: a disabled interactive-selection surface refuses
    // pointer placement (programmatic selection still applies).
    #[test]
    fn interactive_selection_off_refuses_pointer_placement() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").interactive_selection(false),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        let state = owner_state(&app, root);
        assert_eq!(state.cursor(), 11, "the press does not move the caret");
        assert!(!state.can_copy());
        assert_eq!(state.selection_policy().can_select, false);
    }

    // WP-11/M01 caret paint (Flutter `selectable_text.dart:173,182`):
    // with show_cursor set, the caret node paints at the cursor's
    // glyph boundary (grapheme 6 of 11 -> x=60 in the fixture) with
    // the default 2.0 width.
    #[test]
    fn show_cursor_paints_the_caret_at_the_cursor() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").show_cursor(true),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        assert_eq!(owner_state(&app, root).cursor(), 6);
        app.update();

        let caret = owner_state(&app, root).caret_entity.expect("caret spawned");
        assert_eq!(
            app.world().get::<Visibility>(caret),
            Some(&Visibility::Inherited),
            "the caret shows while show_cursor is set"
        );
        let node = app.world().get::<Node>(caret).unwrap();
        assert_eq!(node.left, Val::Px(60.0));
        assert_eq!(node.width, Val::Px(2.0));
    }

    // WP-11/M01 copy helper contract: no selection / no clipboard
    // both refuse without writing.
    #[test]
    fn copy_helper_refuses_without_selection_or_clipboard() {
        let mut state = SelectableTextState::new("hello");
        let mut clipboard = Clipboard::default();
        assert!(!copy_selectable_selection(&state, Some(&mut clipboard)));
        state.select_all();
        assert!(!copy_selectable_selection(&state, None));
        assert!(copy_selectable_selection(&state, Some(&mut clipboard)));
        let mut read = clipboard.fetch_text();
        assert_eq!(
            match read.poll_result() {
                Some(Ok(text)) => text,
                _ => String::new(),
            },
            "hello"
        );
    }

    fn spawn_parent(app: &mut App) -> Entity {
        let parent = app.world_mut().spawn(Node::default()).id();
        app.world_mut().flush();
        parent
    }

    fn spawn_selectable_under(app: &mut App, parent: Entity, builder: UiSelectableText) -> Entity {
        let root = {
            let mut commands = app.world_mut().commands();
            builder.spawn_into(&mut commands, Some(parent))
        };
        app.world_mut().flush();
        root
    }

    fn toolbar_portals(app: &mut App) -> Vec<Entity> {
        let mut query = app
            .world_mut()
            .query::<(Entity, &super::SelectableTextToolbarPortal)>();
        query.iter(app.world()).map(|(entity, _)| entity).collect()
    }

    fn toolbar_button_count(app: &mut App) -> usize {
        let mut query = app
            .world_mut()
            .query::<&super::SelectableTextToolbarButton>();
        query.iter(app.world()).count()
    }

    // Issue #44: the toolbar portal is a sibling of the text under
    // the same parent, so despawning only the text used to leave
    // the portal (and its buttons) behind.
    #[test]
    fn toolbar_portal_despawns_when_text_despawns_under_parent() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let root = spawn_selectable_under(
            &mut app,
            parent,
            UiSelectableText::new("hello").selection_toolbar(true),
        );
        let portals = toolbar_portals(&mut app);
        assert_eq!(portals.len(), 1, "one portal spawned beside the text");
        assert!(toolbar_button_count(&mut app) > 0, "portal carries buttons");

        app.world_mut().despawn(root);
        app.update();

        assert!(app.world().get_entity(parent).is_ok(), "parent survives");
        for portal in portals {
            assert!(
                app.world().get_entity(portal).is_err(),
                "the toolbar portal despawns with its text"
            );
        }
        assert_eq!(
            toolbar_button_count(&mut app),
            0,
            "the toolbar buttons despawn with the portal"
        );
    }

    // Issue #44 (no-parent shape): a parentless text's portal has
    // no hierarchy link to the text at all and must still go.
    #[test]
    fn toolbar_portal_despawns_when_parentless_text_despawns() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello").selection_toolbar(true),
        );
        let portals = toolbar_portals(&mut app);
        assert_eq!(portals.len(), 1, "one portal spawned beside the text");

        app.world_mut().despawn(root);
        app.update();

        for portal in portals {
            assert!(
                app.world().get_entity(portal).is_err(),
                "the toolbar portal despawns with its parentless text"
            );
        }
    }

    // Issue #44: despawning the shared parent takes text and
    // toolbar together (hierarchy cascade, no double despawn).
    #[test]
    fn toolbar_portal_and_text_despawn_with_parent() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let root = spawn_selectable_under(
            &mut app,
            parent,
            UiSelectableText::new("hello").selection_toolbar(true),
        );
        let portals = toolbar_portals(&mut app);
        assert_eq!(portals.len(), 1, "one portal spawned beside the text");

        app.world_mut().despawn(parent);
        app.update();

        assert!(app.world().get_entity(root).is_err(), "text despawns");
        for portal in portals {
            assert!(
                app.world().get_entity(portal).is_err(),
                "the toolbar portal despawns with the parent"
            );
        }
    }

    // Issue #44: removing the state component (without despawning
    // the entity) despawns the toolbar too — the portal only ever
    // serves that state, so keeping it would leak a dead toolbar.
    #[test]
    fn toolbar_portal_despawns_when_state_component_removed() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let root = spawn_selectable_under(
            &mut app,
            parent,
            UiSelectableText::new("hello").selection_toolbar(true),
        );
        let portals = toolbar_portals(&mut app);
        assert_eq!(portals.len(), 1, "one portal spawned beside the text");

        app.world_mut()
            .entity_mut(root)
            .remove::<SelectableTextState>();
        app.update();

        assert!(
            app.world().get_entity(root).is_ok(),
            "the entity itself survives the component removal"
        );
        for portal in portals {
            assert!(
                app.world().get_entity(portal).is_err(),
                "the toolbar portal despawns with its state"
            );
        }
    }

    // Issue #44: a toolbar that is currently open (visible) goes
    // away with its text like a closed one.
    #[test]
    fn open_toolbar_portal_despawns_when_text_despawns() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let root = spawn_selectable_under(
            &mut app,
            parent,
            UiSelectableText::new("hello world").selection_toolbar(true),
        );
        let portal_entity = owner_state(&app, root)
            .toolbar_entity
            .expect("portal spawned");
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        app.update();
        assert!(
            app.world()
                .get::<OverlayPortal>(portal_entity)
                .unwrap()
                .open,
            "the toolbar is open before the despawn"
        );

        app.world_mut().despawn(root);
        app.update();

        assert!(
            app.world().get_entity(portal_entity).is_err(),
            "the open toolbar portal despawns with its text"
        );
    }

    // Issue #44: despawning the toolbar first must not turn the
    // later text despawn into an error.
    #[test]
    fn despawning_toolbar_first_then_text_is_clean() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let root = spawn_selectable_under(
            &mut app,
            parent,
            UiSelectableText::new("hello").selection_toolbar(true),
        );
        let portal_entity = owner_state(&app, root)
            .toolbar_entity
            .expect("portal spawned");

        app.world_mut().despawn(portal_entity);
        app.update();
        assert!(
            app.world().get_entity(portal_entity).is_err(),
            "the portal is gone first"
        );

        app.world_mut().despawn(root);
        app.update();
        assert!(
            app.world().get_entity(root).is_err(),
            "the text despawns cleanly afterwards"
        );
    }

    // Issue #44: a list/page rebuilding its text under one parent
    // must not accumulate portals.
    #[test]
    fn rebuilding_text_ten_times_leaves_one_toolbar_portal() {
        let mut app = test_app();
        let parent = spawn_parent(&mut app);
        let mut current: Option<Entity> = None;
        for _ in 0..10 {
            if let Some(old) = current {
                app.world_mut().despawn(old);
                app.update();
            }
            current = Some(spawn_selectable_under(
                &mut app,
                parent,
                UiSelectableText::new("hello").selection_toolbar(true),
            ));
            app.update();
            assert_eq!(
                toolbar_portals(&mut app).len(),
                1,
                "exactly one portal after each rebuild"
            );
        }
    }

    // Issue #58 idle-work probe: counts `Changed<...>` hits on the
    // selectable entities from a system chained after the syncs.
    #[derive(bevy::ecs::resource::Resource, Default)]
    struct SelectableIdleProbe {
        frames_seen: usize,
        state_hits: usize,
        text_hits: usize,
        node_hits: usize,
        visibility_hits: usize,
        portal_hits: usize,
    }

    #[derive(bevy::ecs::resource::Resource, Default)]
    struct SelectableIdleTargets {
        nodes: Vec<Entity>,
        texts: Vec<Entity>,
        portal: Option<Entity>,
    }

    fn probe_selectable_idle(
        mut probe: bevy::ecs::system::ResMut<SelectableIdleProbe>,
        targets: bevy::ecs::system::Res<SelectableIdleTargets>,
        states: bevy::ecs::system::Query<(), bevy::ecs::query::Changed<SelectableTextState>>,
        texts: bevy::ecs::system::Query<(Entity, &Text), bevy::ecs::query::Changed<Text>>,
        nodes: bevy::ecs::system::Query<(Entity, &Node), bevy::ecs::query::Changed<Node>>,
        visibilities: bevy::ecs::system::Query<
            (Entity, &Visibility),
            bevy::ecs::query::Changed<Visibility>,
        >,
        portals: bevy::ecs::system::Query<
            (Entity, &OverlayPortal),
            bevy::ecs::query::Changed<OverlayPortal>,
        >,
    ) {
        probe.frames_seen += 1;
        probe.state_hits += states.iter().count();
        probe.text_hits += texts
            .iter()
            .filter(|(entity, _)| targets.texts.contains(entity))
            .count();
        probe.node_hits += nodes
            .iter()
            .filter(|(entity, _)| targets.nodes.contains(entity))
            .count();
        probe.visibility_hits += visibilities
            .iter()
            .filter(|(entity, _)| targets.nodes.contains(entity))
            .count();
        probe.portal_hits += portals
            .iter()
            .filter(|(entity, _)| targets.portal == Some(*entity))
            .count();
    }

    // Issue #58: once settled, idle frames must not rewrite the
    // state, the painted text, the caret/handle nodes, or the
    // toolbar portal.
    #[test]
    fn selectable_syncs_do_no_idle_writes_after_settling() {
        use bevy::ecs::schedule::IntoScheduleConfigs as _;
        let mut app = test_app();
        app.init_resource::<SelectableIdleProbe>();
        app.init_resource::<SelectableIdleTargets>();
        app.add_systems(
            bevy::app::Update,
            probe_selectable_idle.after(super::sync_selectable_text_position_system),
        );
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world")
                .show_cursor(true)
                .selection_toolbar(true),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));

        let state = owner_state(&app, root);
        let caret = state.caret_entity.expect("caret spawned");
        let portal = state.toolbar_entity.expect("portal spawned");
        let mut node_targets: Vec<Entity> = handle_entities(&mut app, root)
            .into_iter()
            .map(|(entity, _)| entity)
            .collect();
        node_targets.push(caret);
        {
            let mut targets = app.world_mut().resource_mut::<SelectableIdleTargets>();
            targets.nodes = node_targets;
            targets.texts = vec![state.text_entity()];
            targets.portal = Some(portal);
        }

        // Let paint/layout one-frame lags drain, then forget the
        // settling frames and count a batch of idle frames.
        for _ in 0..12 {
            app.update();
        }
        *app.world_mut().resource_mut::<SelectableIdleProbe>() = SelectableIdleProbe::default();
        for _ in 0..6 {
            app.update();
        }

        let probe = app.world().resource::<SelectableIdleProbe>();
        assert_eq!(probe.frames_seen, 6, "the probe ran on every idle frame");
        assert_eq!(
            probe.state_hits, 0,
            "paint sync must not mark SelectableTextState on idle frames"
        );
        assert_eq!(
            probe.text_hits, 0,
            "paint sync must not rewrite the painted Text on idle frames"
        );
        assert_eq!(
            probe.node_hits, 0,
            "position sync must not mark caret/handle Node on idle frames"
        );
        assert_eq!(
            probe.visibility_hits, 0,
            "position sync must not mark caret/handle Visibility on idle frames"
        );
        assert_eq!(
            probe.portal_hits, 0,
            "position sync must not mark the toolbar portal on idle frames"
        );
    }

    // Issue #58 guard: the caret follows layout changes that arrive
    // without any state change (resize / reshape finishes a frame
    // after the state change), and hides when the layout goes away.
    #[test]
    fn caret_follows_layout_only_change_and_hides_without_layout() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").show_cursor(true),
        );
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        app.update();
        let text_entity = owner_state(&app, root).text_entity();
        let caret = owner_state(&app, root).caret_entity.expect("caret spawned");
        assert_eq!(
            app.world().get::<Node>(caret).unwrap().left,
            Val::Px(60.0),
            "caret starts at grapheme 6 of the fixture layout"
        );

        // Shift every glyph 20px right without touching the state:
        // only the layout change may move the caret.
        {
            let mut layout = app
                .world_mut()
                .get_mut::<TextLayoutInfo>(text_entity)
                .unwrap();
            for glyph in &mut layout.glyphs {
                glyph.position.x += 20.0;
            }
        }
        app.update();
        assert_eq!(
            app.world().get::<Node>(caret).unwrap().left,
            Val::Px(80.0),
            "caret follows the layout-only change in the same frame"
        );

        app.world_mut()
            .entity_mut(text_entity)
            .remove::<TextLayoutInfo>();
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(caret),
            Some(&Visibility::Hidden),
            "caret hides when its text layout is removed"
        );
    }

    // Issue #58 guard: a `selection_color`-only change (no segment
    // change) still repaints the highlight in the same frame.
    #[test]
    fn selection_color_change_repaints_highlight_same_frame() {
        let mut app = test_app();
        let root = spawn_selectable(&mut app, UiSelectableText::new("hello world"));
        insert_line_layout(&mut app, root);
        press(&mut app, root, Vec2::new(65.0, 10.0), 1);
        drag(&mut app, root, Vec2::new(25.0, 10.0));
        app.update();

        let new_color = bevy::color::Color::srgb(1.0, 0.0, 0.0);
        app.world_mut()
            .get_mut::<SelectableTextState>(root)
            .unwrap()
            .selection_color = new_color;
        app.update();

        let mut backgrounds: Vec<bevy::color::Color> = Vec::new();
        {
            let mut query = app
                .world_mut()
                .query::<Option<&bevy::text::TextBackgroundColor>>();
            for background in query.iter(app.world()).flatten() {
                backgrounds.push(background.0);
            }
        }
        assert_eq!(
            backgrounds,
            vec![new_color],
            "the highlighted span carries the new selection colour same-frame"
        );
    }

    // Issue #58 guard: value replacement and caret toggles/resizes
    // through the state still land in the same frame.
    #[test]
    fn value_and_caret_toggles_apply_same_frame() {
        let mut app = test_app();
        let root = spawn_selectable(
            &mut app,
            UiSelectableText::new("hello world").show_cursor(true),
        );
        insert_line_layout(&mut app, root);
        app.update();
        let text_entity = owner_state(&app, root).text_entity();
        let caret = owner_state(&app, root).caret_entity.expect("caret spawned");

        app.world_mut()
            .get_mut::<SelectableTextState>(root)
            .unwrap()
            .set_text("goodbye");
        app.update();
        assert_eq!(
            app.world().get::<Text>(text_entity).unwrap().0,
            "goodbye",
            "the repaint lands in the same frame as the value change"
        );

        {
            let mut state = app
                .world_mut()
                .get_mut::<SelectableTextState>(root)
                .unwrap();
            state.show_cursor = false;
        }
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(caret),
            Some(&Visibility::Hidden),
            "hiding the cursor applies same-frame"
        );

        {
            let mut state = app
                .world_mut()
                .get_mut::<SelectableTextState>(root)
                .unwrap();
            state.show_cursor = true;
            state.cursor_width = 5.0;
        }
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(caret),
            Some(&Visibility::Inherited),
            "showing the cursor applies same-frame"
        );
        assert_eq!(
            app.world().get::<Node>(caret).unwrap().width,
            Val::Px(5.0),
            "the new cursor width applies same-frame"
        );
    }

    // Text fields of the design systems put `SelectionHandle` on their
    // own handles and show them themselves; the sync must not hide them.
    #[test]
    fn handles_of_other_widgets_keep_their_visibility() {
        let mut app = test_app();
        let owner = app.world_mut().spawn(Node::default()).id();
        let handle = app
            .world_mut()
            .spawn((
                SelectionHandle::new(owner, crate::display::SelectionHandleSide::Start),
                Node::default(),
                Visibility::Inherited,
            ))
            .id();
        app.update();
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(handle),
            Some(&Visibility::Inherited)
        );
    }
}

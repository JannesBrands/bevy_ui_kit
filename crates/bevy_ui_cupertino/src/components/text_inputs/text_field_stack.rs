//! Stacked text slot of Cupertino text fields and search fields (WP-5,
//! C04/C05).
//!
//! Flutter stacks the placeholder *under* the editable text on the
//! same slot (`_BaselineAlignedStack`, `cupertino/text_field.dart:1403-1409`),
//! so the placeholder never pushes the caret sideways: the caret sits
//! at the text start whether or not a placeholder is painted. This
//! module spawns that stack: an invisible container
//! ([`CupertinoTextFieldStack`]) holding
//!
//! * the placeholder as a `PositionType::Absolute` underlay spanning
//!   the slot (same insets as the value),
//! * the value text in flow inside an internal foundation [`ScrollView`]
//!   ([`CupertinoTextFieldScrollView`]) — horizontal for single-line
//!   fields, where [`LineBreak::NoWrap`] keeps the value on one line and
//!   the scroll offset (driven by `super::text_field_scroll`) follows
//!   the caret instead of wrapping, and vertical for multiline fields
//!   capped to `max_lines` visible lines (WP-28-1/TXT-04 rest),
//! * the native `TextInput`/`EditableText` editor pair on that value
//!   entity since WP-11/A-03 (`super::native_projection` mirrors it with
//!   the controller state),
//! * the caret as an absolute node in the slot, positioned from the
//!   value's glyph layout by `super::text_field_scroll`,
//! * the teardrop selection handles (WP-19-1/CUP-18) at the
//!   selection endpoints, positioned by the same pass
//!   (`super::text_field_handles`),
//! * the text magnifier loupe (WP-21-3/CUP-17) over the dragged
//!   endpoint, positioned by the same pass
//!   (`super::text_field_magnifier`).
//!
//! The stack reserves height (`min_height` from the vertical insets plus
//! one line height, or `min_lines` on multiline fields) so an empty field
//! whose value paints nothing and whose placeholder is out of flow keeps
//! the surface height Flutter's editable text gives it.

use super::native_projection::{CupertinoNativeTextInput, tracked_native_editable_text};
use super::text_field::spawn_caret;
use super::text_field_handles::spawn_selection_handles;
use super::text_field_magnifier::spawn_text_magnifier;
use super::text_field_sync::selection_style;
use super::{
    ChildOf, Color, Commands, Component, CupertinoColors, CupertinoDynamicColor,
    CupertinoTextColor, CupertinoTextFieldPlaceholderText, CupertinoTextFieldState,
    CupertinoTextFieldValueText, CupertinoThemeData, Display, Entity, FlexDirection, Justify, Node,
    Pickable, PositionType, TEXT_FIELD_LINE_HEIGHT_FACTOR, TextColor, TextLayout, UiRect, Val,
    spawn_text_node,
};
use bevy::math::Vec2;
use bevy::text::{LineBreak, TextReadWriteMode};
use bevy::ui::ScrollPosition;
use bevy::ui_widgets::TextInput;
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::scroll::{ScrollPhysics, ScrollViewState};
use bevy_ui_foundation::{IntoUiElement, ScrollAxis, ScrollView, Styled};

/// Stacked editing slot of a text or search field (WP-5, C04).
///
/// Owns no visual state of its own: the placeholder underlay, the
/// in-flow value (inside [`CupertinoTextFieldScrollView`], horizontal
/// on single-line fields and vertical on multiline fields), and the
/// absolute caret are its children.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldStack {
    /// Owning text field root.
    pub owner: Entity,
}

/// Value insets of a [`CupertinoTextFieldStack`], recorded at spawn
/// so the caret-scroll pass can position the caret and size the
/// scroll content without reading the value node's `Node` (which
/// would conflict with the stack/caret `Node` writes in the same
/// system).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct CupertinoTextFieldStackPadding {
    /// Left inset in logical px.
    pub(super) left: f32,
    /// Right inset in logical px.
    pub(super) right: f32,
    /// Top inset in logical px.
    pub(super) top: f32,
    /// Bottom inset in logical px.
    pub(super) bottom: f32,
}

/// Internal foundation scroll view holding a field's value text
/// (WP-5, C05 + WP-28-1/TXT-04 rest).
///
/// Single-line fields carry a horizontal viewport (`NoWrap`); multiline
/// fields carry a vertical viewport capped to `max_lines` visible lines
/// (or the host-constrained height).
///
/// The field's `ScrollViewState`/`ScrollPosition` pair holds the
/// caret-reveal offset maintained by `super::text_field_scroll` from the
/// caret's glyph position plus the state's `scroll_padding_dp` (Flutter
/// `scrollPadding`, default `20`, `cupertino/text_field.dart:290`).
///
/// User drag/wheel scrolling is disabled
/// ([`ScrollPhysics::NeverScrollable`]): pointer drags on the surface
/// place/extend the selection instead of scrolling the text. This mirrors
/// Flutter's `EditableText` viewport, whose position is caret-driven and
/// also receives macOS Home/End/Page scroll intents
/// (`editable_text.dart:5651-5687`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldScrollView {
    /// Owning text field root.
    pub owner: Entity,
}

/// Explicit macOS scroll intent latched on the field's scroll view
/// (WP-27-1/TXT-04 rest): the keyboard dispatch jumps the viewport
/// (Home/End/Page) without moving the caret, and the caret-scroll
/// pass must not immediately pull the viewport back to the caret.
///
/// The hold carries the state's value/caret signature at jump
/// time: while unchanged the reveal stands down; the first
/// caret/value change retires the hold and the reveal resumes.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct CupertinoTextFieldScrollHold {
    /// State signature captured at jump time.
    pub(super) signature: u64,
}

/// Host handle to a field's internal value scroll view (WP-14/F7 +
/// WP-28-1/TXT-04 rest).
///
/// The `scrollController` binding: inserted on every field root at
/// spawn, pointing at the internal [`ScrollView`] entity (horizontal
/// for single-line fields, vertical for multiline fields).
///
/// Hosts read/write that entity's `ScrollViewState`/`ScrollPosition` to
/// drive or observe the caret-reveal offset (a focused field's
/// caret-scroll pass owns the offset and overrides manual writes, as
/// in Flutter).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldScrollBinding {
    /// Owning text field root.
    pub owner: Entity,
    /// The internal value scroll-view entity.
    pub scroll_view: Entity,
}

/// Marker that a field's undo history is live through its state (WP-14/F7).
///
/// The `undoController` handle: inserted on every text/search
/// field root at spawn. Flutter passes an `UndoHistoryController`
/// in; the ECS equivalent is the persistent `TextEditCore` history
/// behind [`CupertinoTextFieldState`], driven through
/// `undo`/`redo`/`can_undo`/`can_redo` and capped with
/// `set_undo_history_limit`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldUndoController {
    /// Owning text field root (the state lives there).
    pub owner: Entity,
}

/// Extracts the logical-pixel value of a [`Val::Px`] inset.
///
/// Non-`Px` variants and non-finite, zero, or negative values count as `0`.
#[must_use]
pub(super) fn val_px(value: Val) -> f32 {
    match value {
        Val::Px(px) if px.is_finite() && px > 0.0 => px,
        _ => 0.0,
    }
}

/// Number of lines the stack reserves height for: one for single-line
/// fields, else the state's `min_lines` (floored at one).
#[must_use]
pub(super) fn reserved_line_count(state: &CupertinoTextFieldState) -> usize {
    if state.is_multi_line() {
        state.min_lines.unwrap_or(1).max(1)
    } else {
        1
    }
}

/// Reserved stack height in logical pixels: the value's vertical
/// insets plus `lines` line heights at `line_height_dp`.
#[must_use]
pub(super) fn reserved_min_height_dp(
    state: &CupertinoTextFieldState,
    vertical_padding_dp: f32,
    line_height_dp: f32,
) -> f32 {
    reserved_height_for_lines(
        state.min_lines,
        state.is_multi_line(),
        vertical_padding_dp,
        line_height_dp,
    )
}

/// Reserved height for `min_lines` rows (`1` for single-line or unset
/// minima) at `line_height_dp` plus vertical insets.
fn reserved_height_for_lines(
    min_lines: Option<usize>,
    multiline: bool,
    vertical_padding_dp: f32,
    line_height_dp: f32,
) -> f32 {
    let padding = positive_or(vertical_padding_dp, 0.0);
    let line = positive_or(line_height_dp, 0.0);
    let lines = if multiline {
        min_lines.unwrap_or(1).max(1)
    } else {
        1
    };
    let lines = u32::try_from(lines).unwrap_or(u32::MAX);
    // `f32::from(u32)` is exact for line counts; the conversion goes
    // through the crate's checked helper convention instead of `as`.
    let lines_f = super::u32_to_f32(lines);
    lines_f.mul_add(line, padding)
}

/// Maximum viewport height in logical pixels for a multiline,
/// non-expanding field capped to `max_lines` (found-text-input
/// WP-29-1/TXT-27): `None` for unlimited multiline and `expands`.
#[must_use]
pub(super) fn max_scroll_height_dp(
    expands: bool,
    multiline: bool,
    max_lines: Option<usize>,
    font_size_dp: f32,
    vertical_padding_dp: f32,
) -> Option<f32> {
    if expands || !multiline {
        return None;
    }
    let lines = max_lines.filter(|lines| *lines > 0)?;
    let line_height = if font_size_dp.is_finite() && font_size_dp > 0.0 {
        font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR
    } else {
        0.0
    };
    let height = reserved_height_for_lines(Some(lines), true, vertical_padding_dp, line_height);
    (height.is_finite() && height > 0.0).then_some(height)
}

/// Applies the spawn-time and runtime layout shape of a field's
/// internal value scroll view (found-text-input WP-29-1/TXT-27 + TXT-29).
///
/// Single-line fields are a horizontal `NoWrap` viewport that fills the
/// row width.
///
/// Multiline fields are vertical: `expands` fields fill the parent
/// height (`flex_basis: 0`, `flex_grow: 1`), while regular multiline
/// fields keep an auto flex basis so the stack and viewport grow with
/// the wrapped content between `min_lines` and `max_lines`.
///
/// Taffy treats scroll containers' intrinsic main size as their flex
/// basis; a zero basis collapsed them to `min_height`. The `max_height`
/// cap bounds the viewport at `max_lines` rows.
pub(super) fn configure_value_scroll_node(
    node: &mut Node,
    multiline: bool,
    expands: bool,
    max_lines: Option<usize>,
    font_size_dp: f32,
    vertical_padding_dp: f32,
) {
    if multiline {
        node.flex_direction = FlexDirection::Column;
        node.overflow = ScrollAxis::Vertical.overflow();
        node.width = Val::Percent(100.0);
        node.min_width = Val::Px(0.0);
        node.min_height = Val::Px(0.0);
        if expands {
            node.flex_basis = Val::Px(0.0);
            node.flex_grow = 1.0;
            node.flex_shrink = 1.0;
        } else {
            node.flex_basis = Val::Auto;
            node.flex_grow = 1.0;
            node.flex_shrink = 0.0;
        }
        node.max_height = max_scroll_height_dp(
            expands,
            multiline,
            max_lines,
            font_size_dp,
            vertical_padding_dp,
        )
        .map_or(Val::Auto, Val::Px);
    } else {
        node.flex_direction = FlexDirection::Row;
        node.overflow = ScrollAxis::Horizontal.overflow();
        node.width = Val::Percent(100.0);
        node.flex_basis = Val::Auto;
        node.flex_grow = 0.0;
        node.flex_shrink = 0.0;
        node.min_width = Val::Auto;
        node.min_height = Val::Px(0.0);
        node.max_height = Val::Auto;
    }
}

/// Whether `node` already carries the shape
/// [`configure_value_scroll_node`] would apply, letting the caret pass
/// skip mutating unchanged nodes (and avoid dirtying layout every frame).
pub(super) fn value_scroll_node_matches(
    node: &Node,
    multiline: bool,
    expands: bool,
    max_lines: Option<usize>,
    font_size_dp: f32,
    vertical_padding_dp: f32,
) -> bool {
    let expected_max = if multiline {
        max_scroll_height_dp(
            expands,
            multiline,
            max_lines,
            font_size_dp,
            vertical_padding_dp,
        )
        .map_or(Val::Auto, Val::Px)
    } else {
        Val::Auto
    };
    let (direction, overflow, basis, grow, shrink, min_width) = if multiline {
        (
            FlexDirection::Column,
            ScrollAxis::Vertical.overflow(),
            if expands { Val::Px(0.0) } else { Val::Auto },
            1.0,
            if expands { 1.0 } else { 0.0 },
            Val::Px(0.0),
        )
    } else {
        (
            FlexDirection::Row,
            ScrollAxis::Horizontal.overflow(),
            Val::Auto,
            0.0,
            0.0,
            Val::Auto,
        )
    };
    node.flex_direction == direction
        && node.overflow == overflow
        && node.width == Val::Percent(100.0)
        && node.flex_basis == basis
        && (node.flex_grow - grow).abs() <= f32::EPSILON
        && (node.flex_shrink - shrink).abs() <= f32::EPSILON
        && node.min_width == min_width
        && node.min_height == Val::Px(0.0)
        && node.max_height == expected_max
}

/// Spawn-time inputs shared by the text-field and search-field stacks.
pub(super) struct TextFieldStackSpawn<'a> {
    /// Surface entity the stack is parented under (the search field's
    /// root is its own surface).
    pub(super) surface: Entity,
    /// Owning field root recorded on every marker.
    pub(super) owner: Entity,
    /// Theme resolving colours at spawn.
    pub(super) theme: &'a CupertinoThemeData,
    /// Field state cloned into the slot's texts.
    pub(super) state: &'a CupertinoTextFieldState,
    /// Body font size in logical pixels.
    pub(super) font_size_dp: f32,
    /// Resolved text justification (alignment against direction).
    pub(super) justify: Justify,
    /// Value/placeholder insets (the placeholder underlay and the
    /// value share them exactly, as in Flutter's padded
    /// `EditableText` slot).
    pub(super) padding: UiRect,
    /// Placeholder text colour binding.
    pub(super) placeholder_color: CupertinoDynamicColor,
}

/// Spawns the stacked editing slot (placeholder underlay, in-flow
/// value, absolute caret) under `surface`.
///
/// Single-line fields (`!state.is_multi_line()`, decided at spawn) wrap
/// the value in a horizontal foundation [`ScrollView`] with
/// [`LineBreak::NoWrap`]. Flutter rebuilds the widget tree on `maxLines`
/// changes; this builder fixes the slot shape when the field spawns.
///
/// Multiline fields wrap it in a vertical [`ScrollView`] capped to
/// `max_lines` visible lines (or the host-constrained height) with
/// wrapping enabled (WP-28-1/TXT-04 rest).
///
/// The visual sync keeps the value's line-break policy in step with later
/// `max_lines` writes; the scroll-view wrapper itself is spawn-shaped.
pub(super) fn spawn_text_field_stack(
    commands: &mut Commands,
    spawn: TextFieldStackSpawn<'_>,
) -> Entity {
    let single_line = !spawn.state.is_multi_line();
    let vertical_padding = val_px(spawn.padding.top) + val_px(spawn.padding.bottom);
    let stack = spawn_stack_container(commands, &spawn, vertical_padding);
    spawn_placeholder_underlay(commands, stack, &spawn);
    // Value: in flow on the same slot, inside an internal viewport
    // (horizontal single-line, vertical multiline).
    let scroll_view = spawn_value_scroll_view(commands, stack, &spawn);
    let value_parent = scroll_view;
    spawn_value_text(commands, value_parent, &spawn, single_line);
    let _caret = spawn_caret(
        commands,
        stack,
        spawn.owner,
        spawn.theme,
        spawn.state,
        spawn.font_size_dp,
        spawn.padding,
    );
    // WP-19-1/CUP-18: teardrop selection handles at the selection
    // endpoints, siblings of the caret in the same slot. Hidden
    // until the caret-scroll pass shows them for a live selection.
    let _handles = spawn_selection_handles(
        commands,
        stack,
        spawn.owner,
        spawn.theme,
        spawn.font_size_dp,
    );
    // WP-21-3/CUP-17: the magnifier loupe over the dragged
    // endpoint, a sibling of the caret/handles in the same slot.
    // Hidden until a pointer drag stamps a gesture (the
    // caret-scroll pass shows and positions it).
    let _magnifier = spawn_text_magnifier(
        commands,
        stack,
        spawn.owner,
        spawn.theme,
        spawn.state,
        spawn.font_size_dp,
        spawn.justify,
    );
    scroll_view
}

/// Spawns the invisible stack container reserving the slot height.
fn spawn_stack_container(
    commands: &mut Commands,
    spawn: &TextFieldStackSpawn<'_>,
    vertical_padding: f32,
) -> Entity {
    commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                flex_basis: Val::Px(0.0),
                min_width: Val::Px(0.0),
                min_height: Val::Px(reserved_min_height_dp(
                    spawn.state,
                    vertical_padding,
                    spawn.font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR,
                )),
                ..Node::default()
            },
            CupertinoTextFieldStack { owner: spawn.owner },
            CupertinoTextFieldStackPadding {
                left: val_px(spawn.padding.left),
                right: val_px(spawn.padding.right),
                top: val_px(spawn.padding.top),
                bottom: val_px(spawn.padding.bottom),
            },
            Pickable::IGNORE,
            ChildOf(spawn.surface),
        ))
        .id()
}

/// Spawns the placeholder underlay: absolute, inset to the slot, same
/// insets as the value. Out of flow, so it can never displace the
/// caret (C04; Flutter stacks it under the editable text,
/// `cupertino/text_field.dart:1398-1411`).
fn spawn_placeholder_underlay(
    commands: &mut Commands,
    stack: Entity,
    spawn: &TextFieldStackSpawn<'_>,
) {
    let placeholder = spawn_text_node(
        commands,
        stack,
        spawn.state.placeholder.clone(),
        &spawn.theme.text_theme.text,
        spawn.font_size_dp,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            padding: spawn.padding,
            display: if spawn.state.has_text() || spawn.state.placeholder.is_empty() {
                Display::None
            } else {
                Display::Flex
            },
            ..Node::default()
        },
    );
    commands.entity(placeholder).insert((
        CupertinoTextFieldPlaceholderText { owner: spawn.owner },
        CupertinoTextColor(spawn.placeholder_color),
        TextColor(spawn.theme.resolved_color(&spawn.placeholder_color)),
        TextLayout::justify(spawn.justify),
    ));
}

/// Spawns the internal value scroll view: horizontal for single-line
/// fields, vertical (capped to `max_lines`) for multiline fields.
fn spawn_value_scroll_view(
    commands: &mut Commands,
    stack: Entity,
    spawn: &TextFieldStackSpawn<'_>,
) -> Entity {
    let multiline = spawn.state.is_multi_line();
    let mut view = if multiline {
        ScrollView::vertical()
    } else {
        ScrollView::horizontal()
    };
    view = view
        .physics(ScrollPhysics::NeverScrollable)
        .show_scrollbar(false)
        // Pinned (zero) extents: the caret-scroll system owns
        // measurement from the value's layout and the viewport's
        // computed size, so the foundation auto-measure pass must
        // not overwrite its extents (WP-5).
        .extents(Vec2::ZERO, Vec2::ZERO);
    view.style_mut().pickable_ignore = true;
    let scroll = view.spawn_into(commands, Some(stack));
    let multiline_shape = spawn.state.is_multi_line();
    let expands = spawn.state.expands;
    let max_lines = spawn.state.max_lines;
    let font_size_dp = spawn.font_size_dp;
    let vertical_padding = val_px(spawn.padding.top) + val_px(spawn.padding.bottom);
    commands.queue(move |world: &mut bevy::ecs::world::World| {
        if let Some(mut node) = world.get_mut::<Node>(scroll) {
            configure_value_scroll_node(
                &mut node,
                multiline_shape,
                expands,
                max_lines,
                font_size_dp,
                vertical_padding,
            );
        }
    });
    commands.entity(scroll).insert((
        CupertinoTextFieldScrollView { owner: spawn.owner },
        Pickable::IGNORE,
    ));
    // The scroll view's extents stay unmeasured until the caret-scroll
    // system publishes layout extents; make sure the state it spawned
    // with (zero extents, auto-measure off via `extents`) is the one
    // the first sync pass sees even if a parent scroll sync ran
    // between spawn and flush.
    let mut scroll_state = ScrollViewState::default();
    scroll_state.axis = if multiline {
        ScrollAxis::Vertical
    } else {
        ScrollAxis::Horizontal
    };
    scroll_state.auto_measure = false;
    scroll_state.physics = ScrollPhysics::NeverScrollable;
    commands
        .entity(scroll)
        .insert((scroll_state, ScrollPosition(Vec2::ZERO)));
    scroll
}

/// Spawns the in-flow value text under `value_parent`.
fn spawn_value_text(
    commands: &mut Commands,
    value_parent: Entity,
    spawn: &TextFieldStackSpawn<'_>,
    single_line: bool,
) {
    let value = spawn_text_node(
        commands,
        value_parent,
        spawn.state.display_text(),
        &spawn.theme.text_theme.text,
        spawn.font_size_dp,
        Node {
            padding: spawn.padding,
            width: Val::Percent(100.0),
            flex_shrink: 0.0,
            ..Node::default()
        },
    );
    // WP-11/A-03: the value entity is the native editor entity. It
    // carries Bevy's `TextInput` marker (`#[require(EditableText)]`
    // upstream, `text_input.rs:71`) with the buffer representation
    // (masked bullets for a secure field) plus the mirror linking it
    // to the owning root state; `super::native_projection` keeps the
    // buffer and the controller state in step in both pipeline modes.
    // A read-only/disabled field spawns in `ReadOnly` mode (the sync
    // keeps it there); the component's absence is upstream's
    // `Editable` default.
    let representation = spawn.state.display_text();
    // `EditableText::new` queues a `TextEnd` move so the fresh editor's
    // caret rests at the end (the spawn caret of a prefilled field);
    // the mirror baseline records the controller caret on the first
    // sync instead of pulling that transient native selection back.
    // The value style is the theme `text` style (tracking -0.41,
    // `cupertino/text_theme.dart:23`), carried by the span as a
    // `LetterSpacing` component (`spawn_text_node`) and seeded into
    // the native editor here, whose style sync never reads that
    // component.
    let editable = tracked_native_editable_text(
        &representation,
        spawn.state.max_chars,
        spawn.state.is_multi_line(),
        spawn.theme.text_theme.text.letter_spacing,
    );
    let keyboard_hints = super::native_projection::soft_keyboard_hints(spawn.state);
    commands.entity(value).insert((
        CupertinoTextFieldValueText { owner: spawn.owner },
        CupertinoTextColor(CupertinoColors::LABEL),
        TextColor(spawn.theme.resolved_color(&CupertinoColors::LABEL)),
        TextLayout::new(
            spawn.justify,
            if single_line {
                LineBreak::NoWrap
            } else {
                LineBreak::WordBoundary
            },
        ),
        CupertinoNativeTextInput::new(spawn.owner, representation),
        TextInput,
        editable,
        selection_style(Color::NONE),
        keyboard_hints,
    ));
    if spawn.state.read_only || spawn.state.disabled {
        commands.entity(value).insert(TextReadWriteMode::ReadOnly);
    }
}

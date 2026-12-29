//! Caret/selection painting for Md3 text fields and search bars
//! (extracted from `animation.rs`, found-text WP-7/T15+T16+T29).
//!
//! Positions come from the foundation layout snapshot
//! ([`TextLayoutMetrics`] over Bevy's shaped `ComputedTextBlock`):
//! the caret boundary and its line's top/height are glyph-accurate
//! cluster positions, and the selection paints one rect per covered
//! line from a small block pool.
//!
//! Without a shaped block (headless
//! hosts before the first layout pass) the former proportional
//! `TextLayoutInfo` mapping — and finally the average-advance
//! estimate — remains the fallback, so the paint never disappears.
//!
//! The blink phase resets on focus gain *and* on any value or
//! selection change (Flutter restarts `_startCursorBlink` on every
//! edit/selection move, `editable_text.dart:3780-3782,4962-4965`;
//! T16).
//!
//! Reduced Motion keeps the caret steadily visible — a deliberate
//! accessibility deviation from Flutter's stopped-ticker
//! invisibility, pinned by test (WP-7 decision record).
//!
//! Every field and search bar keeps the caret inside its internal
//! value scroll view (T29, md-inputs WP-7/T09 Stufe 1 +
//! WP-28-1/TXT-04 rest): horizontal for single-line fields/search and
//! vertical for multiline fields.
//!
//! The caret rect inflated by Flutter's 20px `scrollPadding`
//! (`editable_text.dart:4644-4690`,
//! `1751-1763`) is minimally revealed, in both editing modes, each
//! through the driver that owns the painted glyph shift:
//!
//! * Headless (no `TextInputPlugin`): the field's
//!   [`super::markers::Md3TextFieldValueScrollView`] offset (mirrored
//!   into `ScrollPosition`) is the reveal, and
//!   [`sync_headless_field_viewport_system`] pins the native
//!   `EditableText` viewport offset to zero after Bevy's layout
//!   pass, whose focus/edit reveals would otherwise shift the
//!   glyphs a second time on top of the node shift (the render
//!   extraction subtracts both).
//! * Native (`TextInputPlugin` installed): Bevy's own viewport
//!   reveal owns the glyph shift (its pointer math reads
//!   `viewport.offset`), so this pass only harmonises its margin
//!   fraction to the same absolute 20px (`20 / viewport_width`)
//!   and leaves the Md3 offset at zero — writing both would
//!   double-shift and break click-to-caret placement. The painted
//!   caret, selection, and handles follow the native offset. Bevy paints
//!   its own caret only for entities with a `TextCursorStyle`, which the
//!   fields do not have.
//!
//! Extents are published from the shaped metrics while headless
//! (blurred fields included, so the foundation scroll/a11y readers
//! see the real range; the reveal itself still requires focus,
//! as in Flutter).
//!
//! A runtime flip to multiline resets the wrapper
//! offset to zero so wrapped text is never shifted out of view.
//!
//! Without shaped layout info the pass is a no-op (the reveal
//! lands one frame after the first layout, exactly like
//! Flutter's post-frame `showCaretOnScreen`).
//!
//! The reveal is instant (`jump_to`), not Flutter's 100 ms
//! `animateTo` (`editable_text.dart:4620-4622`) — Stufe 1
//! simplification, mirroring the Cupertino precedent. RTL fields
//! share the layout-space offset formula. Before the first layout,
//! their caret, selection, and handles are placed from the right
//! edge by an estimate (WP-13/X3). Multiline vertical scrolling is capped to `max_lines` at
//! spawn (the internal viewport is spawn-shaped like Cupertino's;
//! `expands` fields fill the parent height and scroll past it).

use bevy_ui_foundation::numeric::positive_or;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use bevy::color::Alpha as _;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Without;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::math::Vec2;
use bevy::prelude::Visibility;
use bevy::text::{ComputedTextBlock, EditableText, LineHeight, TextLayoutInfo};
use bevy::time::Time;
use bevy::ui::{BackgroundColor, ComputedNode, Node, ScrollPosition, UiGlobalTransform, Val};
use bevy_ui_foundation::{
    AxisDirection, NativeTextInputActive, SELECTION_HANDLE_SIZE_DP, ScrollAxis, ScrollViewState,
    SelectionHandle, SelectionHandleSide, TextAffinity, TextLayoutMetrics,
    minimal_caret_scroll_offset_x, minimal_caret_scroll_offset_y, proportional_glyph_ordinal,
};

use bevy::clipboard::ClipboardError;

use crate::core::events::Md3TextChanged;
use crate::core::states::Md3Disabled;
use crate::foundations::color::SemanticToken;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeColorAlpha};
use crate::foundations::typography::TypeScaleToken;
use crate::usize_to_f32;

use super::decoration::affix_visible;
use super::keyboard_traits::TextEditState;
use super::markers::{
    Md3NativeTextInput, Md3TextFieldCaret, Md3TextFieldPrefixSlot, Md3TextFieldScrollHold,
    Md3TextFieldSelectionBlock, Md3TextFieldValueScrollView,
};
use super::search_state::Md3SearchState;
use super::text_state::Md3TextFieldState;

#[path = "caret_paint_helpers.rs"]
mod helpers;
use helpers::{
    InsertionPoint, ValueViewport, configure_value_scroll_node, display_geometry,
    grapheme_prefix_count, in_extent, origin_in_parent, prefix_offset_px, sanitized_inverse,
    selection_rect_for, set_insets, value_scroll_node_matches,
};

/// Flutter's default `scrollPadding` around the caret (20px,
/// `editable_text.dart:1751-1763`).
const CARET_SCROLL_PADDING_DP: f32 = 20.0;

/// Bevy's default text line-height factor (`LineHeight::default()`
/// is `RelativeToFont(1.2)`): the shaped line height of a value text
/// that carries no explicit `LineHeight`, used to centre the caret
/// on a line that reports no height of its own.
const DEFAULT_NATURAL_LINE_HEIGHT_FACTOR: f32 = 1.2;

/// Per-owner paint snapshot, built once per frame from the read-only
/// state queries so the caret, selection-pool, and scroll passes
/// share one derivation.
#[derive(Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "paint snapshot flags mirror independent Flutter state (focused/show_cursor/single_line/native)"
)]
struct CaretSnapshot {
    focused: bool,
    show_cursor: bool,
    affinity: TextAffinity,
    /// String-affix prefix grapheme count (the estimate used when no
    /// pre-spawned prefix entity slot is mounted).
    prefix_graphemes: usize,
    /// Measured logical width of a pre-spawned prefix entity slot
    /// (md-inputs WP-30-1/MAT-24); `Some(0.0)` while hidden so the slot
    /// still suppresses the string-affix fallback.
    prefix_slot_width_dp: Option<f32>,
    selection: Option<(usize, usize)>,
    signature: u64,
    single_line: bool,
    /// Multiline viewport cap from `max_lines` in logical pixels
    /// (TXT-29 runtime shape sync); `None` unbounded/expands.
    max_height_dp: Option<f32>,
    explicit_height: Option<f32>,
    /// The value text's own line-height factor resolved to dp (its
    /// `LineHeight`, or Bevy's 1.2 default): the shaped line height
    /// the caret centres on when the caret's line itself reports
    /// none (an empty field's synthetic line, an empty trailing
    /// line), so the caret tops match the with-text case.
    natural_line_height: Option<f32>,
    /// Display text (value/masked, IME preedit spliced in) the
    /// shaped block was laid out from; metrics grapheme indices
    /// address this text, hence the `display_*` coordinates below
    /// (md-inputs WP-7: the reveal follows the caret *during*
    /// composition instead of freezing while `ime_preedit` lives).
    metrics_text: String,
    /// Caret grapheme index in display-text coordinates (after
    /// the preedit segment while composing).
    display_cursor_grapheme: usize,
    /// Total grapheme count of the display text.
    display_total_graphemes: usize,
    /// Selection grapheme range in display-text coordinates;
    /// while composing, the preedit segment itself.
    display_selection: Option<(usize, usize)>,
    native_here: bool,
    /// Resolved caret colour (md-inputs WP-28-1/29-1/MAT-12): the
    /// error style colour then error role while the field is in error
    /// (unless an explicit `cursor_error_color` wins), the plain/theme
    /// colour otherwise.
    caret_color: bevy::color::Color,
    /// Scheme token the caret colour derives from (`None` for an
    /// explicit colour); the paint pass keeps the caret's
    /// `ThemeBackgroundColor` binding in step so error flips and
    /// scheme repaints stay live.
    caret_token: Option<SemanticToken>,
}

/// Hashes the value/selection signature whose change restarts the
/// blink phase (T16): the raw value, caret byte, selection bytes,
/// and any preedit text.
pub(super) fn blink_signature(
    value: &str,
    cursor_byte: usize,
    selection: Option<(usize, usize)>,
    preedit: Option<&str>,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    cursor_byte.hash(&mut hasher);
    selection.hash(&mut hasher);
    preedit.hash(&mut hasher);
    hasher.finish()
}

/// Top of the caret centred on its line: the shaped line height
/// when the line reports one, else the value text's natural line
/// height (an empty field's synthetic line reports 0), else the
/// line top unchanged. Centring on a missing height would paint
/// the empty-field caret half the preferred/natural difference
/// below its with-text top (parity `textfield_*` `focus_100ms`).
fn caret_line_top(
    line_top: f32,
    shaped_height: Option<f32>,
    natural_height: Option<f32>,
    caret_height: f32,
) -> f32 {
    let line_height = shaped_height
        .filter(|height| *height > 0.0)
        .or(natural_height);
    line_height.map_or(line_top, |line_height| {
        (line_height - caret_height).mul_add(0.5, line_top)
    })
}

/// Blinks the caret of every focused text field and search bar and
/// paints caret/selection geometry (see the module docs).
#[allow(
    clippy::too_many_lines,
    reason = "cohesive caret blink + glyph painting + single-line reveal step (WP-7)"
)]
pub(super) fn blink_text_field_caret_system(
    time: Option<Res<Time>>,
    theme: Option<Res<Md3Theme>>,
    input_border_theme: Option<Res<crate::foundations::state_property::Md3InputBorderThemeData>>,
    native_editing: Option<Res<NativeTextInputActive>>,
    mut carets: Query<
        (
            Entity,
            &mut Md3TextFieldCaret,
            &mut Visibility,
            &mut Node,
            &mut BackgroundColor,
            Option<&mut ThemeBackgroundColor>,
            Option<&ThemeColorAlpha>,
        ),
        Without<Md3TextFieldSelectionBlock>,
    >,
    mut selections: Query<
        (&Md3TextFieldSelectionBlock, &mut Node, &mut Visibility),
        Without<Md3TextFieldCaret>,
    >,
    // WP-11/M02: foundation selection handles positioned from the
    // same snapshots/metrics as the caret and selection pool.
    mut handles: Query<
        (&SelectionHandle, &mut Node, &mut Visibility),
        (
            Without<Md3TextFieldSelectionBlock>,
            Without<Md3TextFieldCaret>,
        ),
    >,
    fields: Query<(Entity, &Md3TextFieldState, Option<&Md3Disabled>)>,
    searches: Query<(Entity, &Md3SearchState, Option<&Md3Disabled>)>,
    values: Query<(
        &Md3NativeTextInput,
        Option<&TextLayoutInfo>,
        Option<&ComputedTextBlock>,
        Option<&ComputedNode>,
        Option<&LineHeight>,
    )>,
    mut scrolls: Query<
        (
            Entity,
            &Md3TextFieldValueScrollView,
            &mut ScrollViewState,
            &mut ScrollPosition,
            Option<&ComputedNode>,
            Option<&Md3TextFieldScrollHold>,
            &mut Node,
        ),
        (
            Without<Md3TextFieldCaret>,
            Without<Md3TextFieldSelectionBlock>,
            Without<SelectionHandle>,
        ),
    >,
    // Native-mode margin harmonisation (md-inputs WP-7): the
    // native viewport reveal fraction is synced to the same
    // absolute 20px `scrollPadding` the headless reveal uses.
    mut editables: Query<(&Md3NativeTextInput, &mut EditableText)>,
    // Pre-spawned prefix entity slots (md-inputs WP-30-1/MAT-24): their
    // laid-out width feeds the caret/selection/handle prefix metric.
    prefix_slots: Query<(&Md3TextFieldPrefixSlot, Option<&ComputedNode>)>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform, Option<&ChildOf>)>,
    mut commands: Commands,
) {
    let reduced_motion = theme.as_deref().is_some_and(|theme| theme.reduced_motion);
    // WP-13/X3: under RTL the caret/selection offsets mirror to the
    // right edge (text block hugs the right, glyphs run from there).
    let rtl = theme
        .as_deref()
        .is_some_and(|theme| theme.direction.is_rtl());
    let text_scale = theme.as_deref().map_or(1.0, Md3Theme::effective_text_scale);
    let font_size = 16.0 * text_scale;
    let delta_secs = time.as_deref().map_or(0.0, Time::delta_secs);
    let native_active = native_editing.as_deref().is_some_and(|enabled| enabled.0);
    // md-inputs WP-28-1/MAT-12: the caret colour chain resolves
    // against this frame's scheme/theme (error defaults to
    // `scheme.error`).
    let scheme = theme.as_deref().map_or_else(
        || Md3Theme::default().color_scheme(),
        Md3Theme::color_scheme,
    );
    let themed_cursor_color = theme
        .as_deref()
        .and_then(|theme| theme.text_selection_theme.and_then(|t| t.cursor_color));
    let theme_input_theme = theme
        .as_deref()
        .and_then(Md3Theme::effective_input_decoration_theme);
    let input_theme_data = match input_border_theme.as_deref() {
        Some(resource) => Some(resource.clone().filled_from_opt(theme_input_theme.as_ref())),
        None => theme_input_theme,
    };

    // Owners whose text the native editor scrolls (module docs).
    let native_here = |owner: Entity| {
        native_active
            && values
                .iter()
                .any(|(native, _layout, _block, _computed, _line_height)| native.owner == owner)
    };

    // Natural line height per owner from its value text's own
    // `LineHeight` (Bevy's 1.2 default when absent): the centring
    // reference for lines that report no height (empty field,
    // empty trailing line), whose synthetic height is 0.
    let mut natural_line_heights: HashMap<Entity, f32> = HashMap::new();
    for (native, _layout, _block, _computed, line_height) in &values {
        let natural = match line_height {
            Some(LineHeight::Px(px)) if *px > 0.0 => *px,
            Some(LineHeight::RelativeToFont(factor)) if *factor > 0.0 => font_size * factor,
            _ => font_size * DEFAULT_NATURAL_LINE_HEIGHT_FACTOR,
        };
        natural_line_heights.insert(native.owner, natural);
    }

    let mut measured_prefix_widths: HashMap<Entity, f32> = HashMap::new();
    for (slot, computed) in &prefix_slots {
        let width = computed.map_or(0.0, |computed| {
            let inverse = sanitized_inverse(computed.inverse_scale_factor);
            (computed.size().x * inverse).max(0.0)
        });
        measured_prefix_widths.insert(slot.owner, width);
    }
    // Per-owner snapshots, built once from the read-only states.
    let mut snapshots: HashMap<Entity, CaretSnapshot> = HashMap::new();
    for (entity, state, disabled) in &fields {
        let prefix_visible = state.decoration_enabled && affix_visible(state);
        let prefix_slot_width_dp = measured_prefix_widths
            .get(&entity)
            .map(|width| if prefix_visible { *width } else { 0.0 });
        let prefix_graphemes = if prefix_slot_width_dp.is_none() && prefix_visible {
            bevy_ui_foundation::text::grapheme_count(&state.prefix)
        } else {
            0
        };
        let (display_cursor, display_total, display_selection) = display_geometry(
            &state.value,
            state.cursor,
            state.selection,
            state.ime_preedit.as_deref(),
            true,
        );
        let (caret_color, caret_token) = super::decoration::resolve_caret_color(
            state,
            &scheme,
            themed_cursor_color,
            input_theme_data.as_ref(),
        );
        let single_line = !state.effective_multiline();
        let max_height_dp = if single_line {
            Some(super::motion::VALUE_ROW_HEIGHT_DP * text_scale)
        } else {
            let (_, maximum) = state.visible_line_bounds();
            (maximum != usize::MAX)
                .then(|| usize_to_f32(maximum) * super::motion::VALUE_ROW_HEIGHT_DP * text_scale)
        };
        snapshots.insert(
            entity,
            CaretSnapshot {
                focused: state.focused && disabled.is_none(),
                show_cursor: state.show_cursor.unwrap_or(!state.read_only),
                affinity: state.caret_affinity(),
                prefix_graphemes,
                prefix_slot_width_dp,
                selection: state.selection.map(|(start, end)| {
                    (
                        grapheme_prefix_count(&state.value, start),
                        grapheme_prefix_count(&state.value, end),
                    )
                }),
                signature: blink_signature(
                    &state.value,
                    state.cursor,
                    state.selection,
                    state.ime_preedit.as_deref(),
                ),
                single_line,
                max_height_dp,
                explicit_height: state.cursor_height,
                natural_line_height: natural_line_heights.get(&entity).copied(),
                metrics_text: state.display_text(),
                display_cursor_grapheme: display_cursor,
                display_total_graphemes: display_total,
                display_selection,
                native_here: native_here(entity),
                caret_color,
                caret_token,
            },
        );
    }
    for (entity, state, disabled) in &searches {
        let (display_cursor, display_total, display_selection) = display_geometry(
            &state.query,
            state.cursor,
            state.selection,
            state.ime_preedit.as_deref(),
            false,
        );
        snapshots.insert(
            entity,
            CaretSnapshot {
                focused: state.focused && disabled.is_none(),
                show_cursor: true,
                affinity: state.caret_affinity(),
                prefix_graphemes: 0,
                prefix_slot_width_dp: None,
                selection: state.selection.map(|(start, end)| {
                    (
                        grapheme_prefix_count(&state.query, start),
                        grapheme_prefix_count(&state.query, end),
                    )
                }),
                signature: blink_signature(
                    &state.query,
                    state.cursor,
                    state.selection,
                    state.ime_preedit.as_deref(),
                ),
                single_line: true,
                max_height_dp: None,
                explicit_height: None,
                natural_line_height: natural_line_heights.get(&entity).copied(),
                metrics_text: state.display_text(),
                display_cursor_grapheme: display_cursor,
                display_total_graphemes: display_total,
                display_selection,
                native_here: native_here(entity),
                // Search carets have no error state: the scheme
                // primary role throughout (spawn binding).
                caret_color: scheme.color(SemanticToken::Primary),
                caret_token: Some(SemanticToken::Primary),
            },
        );
    }

    // Layout snapshots per owner: shaped metrics plus the layout
    // scale factor (buffer units are physical; Node insets are
    // logical, so paint coordinates divide by the scale).
    let mut metrics_cache: HashMap<Entity, (TextLayoutMetrics, f32)> = HashMap::new();
    for (owner, snapshot) in &snapshots {
        let text = &snapshot.metrics_text;
        if let Some(entry) = values
            .iter()
            .find(|(native, _layout, _block, _computed, _line_height)| native.owner == *owner)
            && let (Some(layout), Some(block)) = (entry.1, entry.2)
            && let Some(metrics) = TextLayoutMetrics::from_computed_text_block(block, text)
        {
            let scale = positive_or(layout.scale_factor, 1.0);
            let aligned = metrics.aligned_to(layout);
            // A shaped-but-empty block (zero width for non-empty
            // text) carries no layout: the native buffer inside the
            // search view header is painted by the text-input plugin
            // without a UI text-layout pass, so its block stays
            // unshaped while expanded. Keep such owners on the
            // measured fallback instead of pinning the caret to the
            // viewport origin via empty metrics.
            if text.is_empty() || aligned.width() > 0.0 {
                metrics_cache.insert(*owner, (aligned, scale));
            }
        }
    }
    let layout_for = |owner: Entity| {
        values
            .iter()
            .find(|(native, _layout, _block, _computed, _line_height)| native.owner == owner)
            .and_then(|(_, layout, _block, _computed, _line_height)| layout)
    };

    // Internal viewport reveal pass (T29 + md-inputs WP-7/T09 +
    // WP-28-1/TXT-04 rest): keep the caret rect inflated by 20px
    // inside the viewport — horizontal for single-line/search,
    // vertical for multiline — each mode through its own driver
    // (module docs). Headless publishes the wrapper extents whenever
    // metrics exist and jumps the offset while focused; native only
    // harmonises the Bevy margin fraction to the same absolute
    // padding (collected here, applied to `editables` below, since
    // this loop owns the scroll queries). A runtime flip to multiline
    // resets the headless horizontal offset.
    let mut viewports: Vec<(Entity, ValueViewport)> = Vec::new();
    let mut native_margins: HashMap<Entity, (Option<f32>, Option<f32>)> = HashMap::new();
    for (
        scroll_entity,
        scroll_marker,
        mut scroll_state,
        mut scroll_position,
        computed,
        scroll_hold,
        mut node,
    ) in &mut scrolls
    {
        let owner = scroll_marker.owner;
        let snapshot = snapshots.get(&owner);
        // WP-27-1/TXT-04: an explicit macOS scroll hold (Home/End/
        // Page jump with the caret unmoved) stands the caret reveal
        // down while the value/selection signature is unchanged;
        // the first change retires the hold and reveals again.
        let hold_active = match (scroll_hold, snapshot) {
            (Some(hold), Some(snapshot)) if hold.signature == snapshot.signature => true,
            (Some(_), _) => {
                commands
                    .entity(scroll_entity)
                    .remove::<Md3TextFieldScrollHold>();
                false
            }
            (None, _) => false,
        };
        if let Some(snapshot) = snapshot {
            // TXT-29: a runtime max_lines flip changes the active
            // axis; reset both offsets and stale extents like Flutter
            // rebuilding the Scrollable/Viewport, then keep the
            // spawn-shaped wrapper matched to the live axis.
            let desired_axis = if snapshot.single_line {
                ScrollAxis::Horizontal
            } else {
                ScrollAxis::Vertical
            };
            if scroll_state.axis != desired_axis {
                scroll_state.axis = desired_axis;
                scroll_state.axis_direction = if snapshot.single_line {
                    AxisDirection::Right
                } else {
                    AxisDirection::Down
                };
                let _ = scroll_state.jump_to(Vec2::ZERO);
                scroll_state.viewport_extent = Vec2::ZERO;
                scroll_state.content_extent = Vec2::ZERO;
            }
            if snapshot.single_line {
                if scroll_state.offset.y != 0.0 {
                    let current_x = scroll_state.offset.x;
                    let _ = scroll_state.jump_to(Vec2::new(current_x, 0.0));
                }
            } else if scroll_state.offset.x != 0.0 {
                let current_y = scroll_state.offset.y;
                let _ = scroll_state.jump_to(Vec2::new(0.0, current_y));
            }
            if !value_scroll_node_matches(&node, snapshot.single_line, snapshot.max_height_dp) {
                configure_value_scroll_node(
                    &mut node,
                    snapshot.single_line,
                    snapshot.max_height_dp,
                );
            }
        }
        if let (Some(snapshot), Some(computed)) = (snapshot, computed)
            && let Some((metrics, scale)) = metrics_cache.get(&owner)
        {
            let inverse = sanitized_inverse(computed.inverse_scale_factor);
            if snapshot.single_line {
                let viewport_width = (computed.size().x * inverse).max(0.0);
                if viewport_width > 0.0 {
                    if snapshot.native_here {
                        native_margins.entry(owner).or_default().0 =
                            Some((CARET_SCROLL_PADDING_DP / viewport_width).clamp(0.0, 0.5));
                    } else {
                        let content_width = metrics.width() / scale;
                        let mut extents_viewport = scroll_state.viewport_extent;
                        extents_viewport.x = viewport_width;
                        extents_viewport.y = 0.0;
                        let mut extents_content = scroll_state.content_extent;
                        extents_content.x = content_width;
                        extents_content.y = 0.0;
                        if scroll_state.viewport_extent != extents_viewport
                            || scroll_state.content_extent != extents_content
                        {
                            scroll_state.set_extents(extents_viewport, extents_content);
                        }
                        if snapshot.focused
                            && !hold_active
                            && let Some(caret) = metrics
                                .caret_position(snapshot.display_cursor_grapheme, snapshot.affinity)
                        {
                            let desired = minimal_caret_scroll_offset_x(
                                scroll_state.offset.x,
                                caret.x / scale,
                                2.0,
                                viewport_width,
                                content_width,
                                CARET_SCROLL_PADDING_DP,
                            );
                            if (desired - scroll_state.offset.x).abs() > f32::EPSILON {
                                let _ = scroll_state.jump_to(Vec2::new(desired, 0.0));
                            }
                        }
                    }
                }
            } else {
                // WP-28-1/TXT-04 rest: multiline fields scroll
                // vertically inside their capped viewport; the caret
                // reveal keeps the line rect inside the viewport with
                // the same 20px padding.
                let viewport_height = (computed.size().y * inverse).max(0.0);
                if viewport_height > 0.0 {
                    let content_height = metrics.height() / scale;
                    let mut extents_viewport = scroll_state.viewport_extent;
                    extents_viewport.x = 0.0;
                    extents_viewport.y = viewport_height;
                    let mut extents_content = scroll_state.content_extent;
                    extents_content.x = 0.0;
                    extents_content.y = content_height;
                    if scroll_state.viewport_extent != extents_viewport
                        || scroll_state.content_extent != extents_content
                    {
                        scroll_state.set_extents(extents_viewport, extents_content);
                    }
                    if snapshot.native_here {
                        native_margins.entry(owner).or_default().1 =
                            Some((CARET_SCROLL_PADDING_DP / viewport_height).clamp(0.0, 0.5));
                    } else if snapshot.focused
                        && !hold_active
                        && let Some(caret) = metrics
                            .caret_position(snapshot.display_cursor_grapheme, snapshot.affinity)
                    {
                        let desired = minimal_caret_scroll_offset_y(
                            scroll_state.offset.y,
                            caret.y / scale,
                            caret.height / scale,
                            viewport_height,
                            content_height,
                            CARET_SCROLL_PADDING_DP,
                        );
                        if (desired - scroll_state.offset.y).abs() > f32::EPSILON {
                            let _ = scroll_state.jump_to(Vec2::new(0.0, desired));
                        }
                    }
                }
            }
        }
        if (scroll_position.0.x - scroll_state.offset.x).abs() > f32::EPSILON
            || (scroll_position.0.y - scroll_state.offset.y).abs() > f32::EPSILON
        {
            scroll_position.0 = scroll_state.offset;
        }
        // The native editor shifts its glyphs instead of the scroll view.
        let native_offset = snapshot
            .filter(|snapshot| snapshot.native_here)
            .and_then(|_| {
                let (_, editable) = editables.iter().find(|(native, _)| native.owner == owner)?;
                let (_, scale) = metrics_cache.get(&owner)?;
                Some(editable.viewport.offset / *scale)
            });
        viewports.push((
            owner,
            ValueViewport {
                offset: native_offset.unwrap_or(scroll_state.offset),
                size: computed.map_or(Vec2::ZERO, |computed| {
                    computed.size() * sanitized_inverse(computed.inverse_scale_factor)
                }),
                origin: origin_in_parent(scroll_entity, &nodes),
            },
        ));
    }
    for (native, mut editable) in &mut editables {
        let Some(margins) = native_margins.get(&native.owner) else {
            continue;
        };
        if let Some(margin) = margins.0
            && editable.cursor_margin.x.to_bits() != margin.to_bits()
        {
            editable.cursor_margin.x = margin;
        }
        if let Some(margin) = margins.1
            && editable.cursor_margin.y.to_bits() != margin.to_bits()
        {
            editable.cursor_margin.y = margin;
        }
    }
    let viewport_for = |owner: Entity| {
        viewports
            .iter()
            .find(|(candidate, _)| *candidate == owner)
            .map_or_else(ValueViewport::default, |(_, viewport)| *viewport)
    };
    // Where the caret or a selection handle goes for a grapheme of the
    // displayed text.
    let insertion_point = |owner: Entity,
                           snapshot: &CaretSnapshot,
                           grapheme: usize,
                           affinity: TextAffinity| {
        let viewport = viewport_for(owner);
        let line = metrics_cache.get(&owner).and_then(|(metrics, scale)| {
            let position = metrics.caret_position(grapheme, affinity)?;
            // An empty line has no alignment.
            let x = if rtl && snapshot.display_total_graphemes == 0 {
                viewport.size.x
            } else {
                position.x / scale
            };
            Some((
                x - viewport.offset.x,
                position.y / scale - viewport.offset.y,
                position.height / scale,
            ))
        });
        let glyph_x = || {
            prefix_offset_px(snapshot, font_size, 0.5)
                + measure_grapheme_x(
                    layout_for(owner),
                    grapheme,
                    snapshot.display_total_graphemes,
                    font_size,
                )
        };
        let mirrored = viewport.mirrored(rtl, line.is_some());
        let x = match line {
            _ if mirrored => glyph_x(),
            Some((x, ..)) => {
                viewport.origin.map_or_else(
                    || prefix_offset_px(snapshot, font_size, 1.0),
                    |origin| origin.x,
                ) + x
            }
            // The measured fallback is in scroll-content
            // coordinates; the caret node insets from the
            // scroll view's parent (bar container, content row,
            // or search header), so add the viewport origin like
            // the metrics branch. Headless owners without layout
            // have no origin and keep the bare fallback.
            None => viewport.origin.map_or(0.0, |origin| origin.x) + glyph_x() - viewport.offset.x,
        };
        InsertionPoint {
            x,
            top: line.map(|(_, y, _)| viewport.origin.map_or(0.0, |origin| origin.y) + y),
            height: line.map(|(_, _, height)| height),
            mirrored,
            in_view: line.is_none_or(|(x, y, height)| {
                (mirrored || in_extent(x, viewport.size.x))
                    && in_extent(height.mul_add(0.5, y), viewport.size.y)
            }),
        }
    };

    for (
        caret_entity,
        mut caret,
        mut visibility,
        mut node,
        mut background,
        mut theme_background,
        caret_alpha,
    ) in &mut carets
    {
        let Some(snapshot) = snapshots.get(&caret.owner) else {
            continue;
        };
        let focused = snapshot.focused;
        // T16: reset on focus gain and on value/selection change.
        let signature_changed =
            caret.blink_signature_seen && caret.blink_signature != snapshot.signature;
        if focused && (!caret.was_focused || signature_changed) {
            caret
                .reborrow()
                .map_unchanged(|caret| &mut caret.blink_elapsed_secs)
                .set_if_neq(0.0);
        }
        caret
            .reborrow()
            .map_unchanged(|caret| &mut caret.was_focused)
            .set_if_neq(focused);
        caret
            .reborrow()
            .map_unchanged(|caret| &mut caret.blink_signature)
            .set_if_neq(snapshot.signature);
        caret
            .reborrow()
            .map_unchanged(|caret| &mut caret.blink_signature_seen)
            .set_if_neq(true);
        if focused && !reduced_motion {
            let elapsed = caret.blink_elapsed_secs + delta_secs;
            caret
                .reborrow()
                .map_unchanged(|caret| &mut caret.blink_elapsed_secs)
                .set_if_neq(elapsed);
        }
        // Reduced Motion keeps the caret steadily visible (the
        // documented WP-7 accessibility deviation from Flutter's
        // stopped-ticker invisibility). The phase is rounded to
        // whole milliseconds before the half-period compare:
        // accumulating frame deltas in `f32` lands a hair below the
        // exact 500 ms boundary (50 x 10 ms = 0.49999979 s) — and a
        // hair either side of the 1 s wrap — which would keep the
        // caret on/off for one extra frame where Flutter's 500 ms
        // timer has already toggled it (`editable_text.dart:4913`).
        let phase_ms = (caret.blink_elapsed_secs * 1_000.0).round() % 1_000.0;
        let blink_on = reduced_motion || phase_ms < 500.0;
        let point = insertion_point(
            caret.owner,
            snapshot,
            snapshot.display_cursor_grapheme,
            snapshot.affinity,
        );
        let next = if focused && snapshot.show_cursor && blink_on && point.in_view {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        // MAT-12: repaint the caret colour live when the error
        // state flips (error role by default, explicit colours
        // unbound), keeping the scheme binding in step.
        // A `ThemeColorAlpha` on the caret (the search editor
        // carries one while it lives in the view header, driven by
        // the view fade) multiplies in here, since this paint owns
        // the colour and would otherwise overwrite the fade solid.
        let caret_color = caret_alpha.map_or(snapshot.caret_color, |alpha| {
            snapshot
                .caret_color
                .with_alpha(snapshot.caret_color.alpha() * alpha.0.clamp(0.0, 1.0))
        });
        if background.0 != caret_color {
            background.0 = caret_color;
        }
        if let Some(token) = snapshot.caret_token {
            match theme_background.as_mut() {
                Some(binding) => {
                    binding
                        .reborrow()
                        .map_unchanged(|binding| &mut binding.0)
                        .set_if_neq(token);
                }
                None => {
                    commands
                        .entity(caret_entity)
                        .insert(ThemeBackgroundColor::new(token));
                }
            }
        } else if theme_background.is_some() {
            commands
                .entity(caret_entity)
                .remove::<ThemeBackgroundColor>();
        }

        // Caret height: an explicit `cursorHeight` wins; otherwise
        // Flutter paints the style's preferred line height
        // (`RenderEditable.cursorHeight` falls back to
        // `preferredLineHeight`, `rendering/editable.dart:1098`), which
        // for the `bodyLarge` input style is its 24 dp line box — not
        // the shaped line's natural font height (19 dp for Inter at
        // 16 sp). The caret centres on its line (Android branch of
        // `getLocalRectForCaret`, `editable.dart:1843-1852`); a line
        // that reports no height (an empty field's synthetic line, an
        // empty trailing line) centres on the value text's own
        // natural line height, so its caret top matches the
        // with-text case instead of sitting half the difference lower.
        let caret_height = snapshot
            .explicit_height
            .unwrap_or_else(|| font_size * TypeScaleToken::BodyLarge.style().line_height_ratio());
        let caret_top = point.top.map(|top| {
            caret_line_top(
                top,
                point.height,
                snapshot.natural_line_height,
                caret_height,
            )
        });
        set_insets(&mut node, point.mirrored, point.x, caret_top);
        if node.height != Val::Px(caret_height) {
            node.height = Val::Px(caret_height);
        }
    }

    // Selection pool paint (T15): one rect per covered line.
    for (block, mut node, mut visibility) in &mut selections {
        let Some(snapshot) = snapshots.get(&block.owner) else {
            continue;
        };
        let viewport = viewport_for(block.owner);
        let metrics = metrics_cache.get(&block.owner);
        let mirrored = viewport.mirrored(rtl, metrics.is_some());
        let (show, left, width, top, height) = selection_rect_for(
            block,
            snapshot,
            metrics,
            layout_for(block.owner),
            font_size,
            viewport,
            mirrored,
        );
        let next = if show && snapshot.focused {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        set_insets(&mut node, mirrored, left, top);
        if node.width != Val::Px(width) {
            node.width = Val::Px(width);
        }
        if let Some(height) = height
            && node.height != Val::Px(height)
        {
            node.height = Val::Px(height);
        }
    }

    // Selection handles (WP-11/M02): positioned from the same
    // snapshot + metrics as the caret (WP-7 metrics first, the
    // proportional glyph fallback otherwise), centred on their
    // endpoint's line. Visible while the field is focused with a
    // selection and the endpoint is in the viewport, like in Flutter.
    for (handle, mut node, mut visibility) in &mut handles {
        let snapshot = snapshots.get(&handle.owner);
        // Endpoint positions are display-text coordinates (the
        // metrics geometry), while visibility stays tied to a live
        // value selection (composing text shows no handles).
        let grapheme = snapshot.and_then(|snapshot| match handle.side {
            SelectionHandleSide::Start => snapshot.display_selection.map(|(start, _)| start),
            SelectionHandleSide::End => snapshot.display_selection.map(|(_, end)| end),
            _ => None,
        });
        let affinity = if handle.side == SelectionHandleSide::End {
            TextAffinity::Upstream
        } else {
            TextAffinity::Downstream
        };
        let point = snapshot
            .filter(|snapshot| snapshot.focused && snapshot.selection.is_some())
            .zip(grapheme)
            .map(|(snapshot, grapheme)| insertion_point(handle.owner, snapshot, grapheme, affinity))
            .filter(|point| point.in_view);
        let next = if point.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *visibility != next {
            *visibility = next;
        }
        let Some(point) = point else {
            continue;
        };
        let centered_x = SELECTION_HANDLE_SIZE_DP.mul_add(-0.5, point.x);
        let centered_top = point.top.zip(point.height).map(|(y, line_height)| {
            SELECTION_HANDLE_SIZE_DP.mul_add(-0.5, line_height.mul_add(0.5, y))
        });
        set_insets(&mut node, point.mirrored, centered_x, centered_top);
    }
}

/// Pins the native `EditableText` viewport offset of headless
/// wrapped fields to zero (md-inputs WP-7/T09 + WP-28-1/TXT-04 rest).
///
/// Headless hosts run no `TextInputPlugin`, so the Md3 scroll-view
/// offset is the only intended glyph shift — but Bevy's layout
/// pass (`update_editable_text_layout`, `UiSystems::PostLayout`)
/// and edit application still reveal the native viewport on focus
/// gains and edits, and the render extraction subtracts that
/// offset from every glyph on top of the `ScrollPosition` node
/// shift, double-scrolling the text away from the caret.
///
/// Every field and search bar now carries an internal value scroll view
/// (horizontal single-line, vertical multiline), so this pins all
/// wrapped owners after both Bevy passes (registration in `mod.rs`),
/// making it the last viewport write before extraction.
///
/// Native hosts are untouched: there the native viewport offset is the
/// reveal (and the pointer mapping's input), harmonised by the
/// margin sync in [`blink_text_field_caret_system`].
pub(super) fn sync_headless_field_viewport_system(
    native_editing: Option<Res<NativeTextInputActive>>,
    scrolls: Query<&Md3TextFieldValueScrollView>,
    mut editables: Query<(&Md3NativeTextInput, &mut EditableText)>,
) {
    if native_editing.as_deref().is_some_and(|enabled| enabled.0) {
        return;
    }
    let owners: Vec<Entity> = scrolls.iter().map(|marker| marker.owner).collect();
    for (native, mut editable) in &mut editables {
        if owners.contains(&native.owner) && editable.viewport.offset != Vec2::ZERO {
            editable.viewport.offset = Vec2::ZERO;
        }
    }
}

/// Maps a grapheme index to an x offset in logical pixels (the
/// pre-WP-7 proportional mapping, retained as the no-layout
/// fallback).
///
/// With layout glyphs the caret grapheme maps
/// proportionally to a glyph ordinal and the boundary is the
/// midpoint between neighbouring glyph centres, converted by the
/// layout scale factor. Without layout an average advance of
/// `0.5 * font_size` per grapheme keeps the caret monotone.
#[must_use]
pub(super) fn measure_grapheme_x(
    layout: Option<&TextLayoutInfo>,
    grapheme_idx: usize,
    total_graphemes: usize,
    font_size_dp: f32,
) -> f32 {
    if let Some(layout) = layout
        && !layout.glyphs.is_empty()
        && layout.size.x > 0.0
        && total_graphemes > 0
    {
        let scale = if layout.scale_factor > 0.0 {
            layout.scale_factor
        } else {
            1.0
        };
        if grapheme_idx >= total_graphemes {
            return layout.size.x / scale;
        }
        let glyph_count = layout.glyphs.len();
        // `proportional_glyph_ordinal` guards `glyph_count < 2`
        // before any clamp (with fewer than two glyphs
        // `clamp(1, glyph_count - 1)` is `clamp(1, 0)` and panics,
        // MD3-03); the average-advance fallback below covers that
        // case exactly like the no-layout path.
        let Some(ordinal) = proportional_glyph_ordinal(grapheme_idx, total_graphemes, glyph_count)
        else {
            return usize_to_f32(grapheme_idx) * font_size_dp * 0.5;
        };
        let previous = layout.glyphs[ordinal - 1].position.x;
        let next = layout.glyphs[ordinal].position.x;
        return f32::midpoint(previous, next) / scale;
    }
    usize_to_f32(grapheme_idx) * font_size_dp * 0.5
}

/// The field scroll views the macOS scroll intents jump
/// (WP-27-1/TXT-04 rest): `(entity, marker, state, position)`.
pub(super) type Md3FieldScrolls<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Md3TextFieldValueScrollView,
        &'static mut ScrollViewState,
        &'static mut ScrollPosition,
    ),
>;
/// Jumps the field's internal value scroll viewport for a macOS
/// scroll-only intent (WP-27-1/TXT-04 rest + WP-28-1/TXT-04 rest;
/// Flutter `ScrollToDocumentBoundaryIntent` / `ScrollIntent`,
/// `editable_text.dart:5651-5687`).
///
/// `page: Some(forward)` pages by
/// one viewport, `None` jumps to the document boundary. Works for
/// single-line fields and search bars (horizontal) as well as
/// multiline fields (vertical).
///
/// The caret never moves; the jump
/// latches a scroll hold (the state's blink signature) so the
/// caret-paint reveal does not immediately pull the viewport back.
pub(super) fn apply_mac_scroll<S: TextEditState>(
    state: &S,
    entity: Entity,
    scrolls: &mut Md3FieldScrolls<'_, '_>,
    commands: &mut Commands,
    page: Option<bool>,
    forward: bool,
) {
    let signature = state.edit_scroll_signature();
    for (scroll_entity, marker, mut scroll_state, mut scroll_position) in scrolls.iter_mut() {
        if marker.owner != entity {
            continue;
        }
        if let Some(page_forward) = page {
            scroll_state.scroll_by_page(page_forward);
        } else {
            scroll_state.scroll_to_document_boundary(forward);
        }
        scroll_position.0 = scroll_state.offset;
        commands
            .entity(scroll_entity)
            .insert(Md3TextFieldScrollHold { signature });
    }
}

/// Deletes the selection only after the clipboard write succeeded
/// (WP-8/T23): a failed write is logged and keeps value and
/// selection, so a Cut can never lose text to a clipboard error
/// (Flutter writes through the platform clipboard before removing
/// the selection, `services/clipboard.dart:26-48`).
pub(super) fn cut_after_clipboard_write<S: TextEditState>(
    state: &mut S,
    entity: Entity,
    write: Result<(), ClipboardError>,
    now_ms: u64,
) -> Option<Md3TextChanged> {
    if let Err(error) = write {
        bevy::log::warn!("Md3 text field: clipboard cut failed: {error}");
        return None;
    }
    state.edit_backspace_at(entity, now_ms)
}

#[cfg(test)]
mod tests {
    use super::helpers::display_geometry;
    use super::measure_grapheme_x;
    use super::{blink_signature, caret_line_top};

    #[test]
    fn blink_signature_changes_on_value_and_selection_moves() {
        // T16: Flutter restarts the blink phase on every value or
        // selection change (`editable_text.dart:3780-3782`); the
        // signature must move with both and stay put otherwise.
        let base = blink_signature("abcd", 2, None, None);
        assert_eq!(base, blink_signature("abcd", 2, None, None));
        assert_ne!(base, blink_signature("abce", 2, None, None), "value change");
        assert_ne!(base, blink_signature("abcd", 3, None, None), "caret move");
        assert_ne!(
            base,
            blink_signature("abcd", 2, Some((0, 2)), None),
            "selection change"
        );
        assert_ne!(
            base,
            blink_signature("abcd", 2, None, Some("x")),
            "preedit change"
        );
    }

    #[test]
    fn empty_line_caret_top_matches_with_text_top() {
        // Parity regression: at the preferred caret height (24 dp)
        // on a natural 19.2 dp line, the centred top sits 2.4 dp
        // above the line top. A line reporting no height (empty
        // field, empty trailing line) must centre on the natural
        // height and land on the same top — not on the line top.
        let with_text = caret_line_top(50.0, Some(19.2), Some(19.2), 24.0);
        assert!((with_text - 47.6).abs() < 0.001, "centred: {with_text}");
        for shaped in [Some(0.0), None] {
            let empty = caret_line_top(50.0, shaped, Some(19.2), 24.0);
            assert!(
                (empty - with_text).abs() < 0.001,
                "empty-line top {empty} must equal with-text top {with_text}"
            );
        }
        // No height information at all: the line top stands.
        assert_eq!(caret_line_top(50.0, Some(0.0), None, 24.0), 50.0);
    }

    #[test]
    fn display_geometry_addresses_display_text_with_and_without_preedit() {
        // No preedit: value coordinates (grapheme indices).
        assert_eq!(
            display_geometry("alpha beta", 5, Some((0, 5)), None, true),
            (5, 10, Some((0, 5)))
        );
        // Field splice: the preedit replaces the selection span;
        // the caret rests after it and the display selection is
        // the composing segment.
        assert_eq!(
            display_geometry("alpha beta", 5, Some((0, 5)), Some("xy"), true),
            (2, 7, Some((0, 2)))
        );
        // Collapsed caret: preedit inserts at the caret.
        assert_eq!(
            display_geometry("abcd", 2, None, Some("xy"), true),
            (4, 6, Some((2, 4)))
        );
        // Off-boundary selection mirrors `display_text`'s append
        // fallback (preedit lands at the end).
        assert_eq!(
            display_geometry("abcd", 2, Some((3, 1)), Some("xy"), true),
            (6, 6, Some((4, 6)))
        );
        // Search splice appends regardless of the selection.
        assert_eq!(
            display_geometry("abcd", 2, Some((0, 2)), Some("xy"), false),
            (6, 6, Some((4, 6)))
        );
        // Combining sequence counts as one grapheme.
        assert_eq!(
            display_geometry("e\u{301}xy", 3, None, Some("z"), true),
            (2, 4, Some((1, 2)))
        );
    }

    #[test]
    fn caret_x_does_not_panic_with_single_glyph_and_multiple_graphemes() {
        use bevy::asset::AssetId;
        use bevy::math::{Rect, Vec2};
        use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

        // One shaped glyph for two graphemes: the proportional mapping
        // must fall back to the average advance instead of clamping
        // into `clamp(1, 0)`.
        let layout = TextLayoutInfo {
            size: Vec2::new(20.0, 16.0),
            glyphs: vec![PositionedGlyph {
                position: Vec2::new(10.0, 8.0),
                atlas_info: GlyphAtlasInfo {
                    texture: AssetId::default(),
                    rect: Rect::new(0.0, 0.0, 10.0, 16.0),
                    offset: Vec2::ZERO,
                    is_alpha_mask: false,
                },
                section_index: 0,
                line_index: 0,
            }],
            ..TextLayoutInfo::default()
        };
        let x = measure_grapheme_x(Some(&layout), 1, 2, 16.0);
        assert!(x.is_finite());
        assert!((x - 8.0).abs() < f32::EPSILON);
    }

    #[test]
    fn end_of_text_x_is_the_shaped_line_end() {
        use bevy::asset::AssetId;
        use bevy::math::{Rect, Vec2};
        use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

        // Shaped width 20 (physical, scale 1) for two graphemes at
        // `bodyLarge`: the end-of-text caret sits at the shaped
        // line end, trailing letter spacing included (Flutter's
        // caret at the text end measures the same way against the
        // recorded references, e.g. filled 'Ada' cols 143 both sides).
        let layout = TextLayoutInfo {
            size: Vec2::new(20.0, 16.0),
            glyphs: vec![
                PositionedGlyph {
                    position: Vec2::new(0.0, 8.0),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 16.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                },
                PositionedGlyph {
                    position: Vec2::new(10.0, 8.0),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, 10.0, 16.0),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                },
            ],
            ..TextLayoutInfo::default()
        };
        let x = measure_grapheme_x(Some(&layout), 2, 2, 16.0);
        assert!(
            (x - 20.0).abs() < f32::EPSILON,
            "end-of-text x {x} is the shaped line end"
        );
        // An empty text falls back to x 0.
        let empty = measure_grapheme_x(Some(&layout), 0, 0, 16.0);
        assert_eq!(empty, 0.0);
    }
}

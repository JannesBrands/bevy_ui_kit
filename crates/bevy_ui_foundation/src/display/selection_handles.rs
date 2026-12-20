//! Selection handles for [`UiSelectableText`](super::UiSelectableText)
//! and the design-system text fields (found-text-input WP-11/M02).
//!
//! Flutter paints two selection handles at the endpoints of an active
//! selection (`widgets/text_selection.dart:109-117,553-590,1239-1362`):
//! dragging the start handle moves the selection's base, dragging the
//! end handle moves its extent. This module is the foundation half of
//! that surface: the [`SelectionHandle`] component, the two handle
//! nodes ([`spawn_selection_handles`]), the drag observer that moves
//! a [`SelectableTextState`](super::SelectableTextState) endpoint,
//! and the pure positioning helper
//! ([`selection_handle_position`]) shared with the design crates.
//!
//! The magnifier loupe itself is not built here (WP-11 verdict M02
//! stood for the foundation half): Bevy 0.20 has no overlay-loupe
//! primitive, so the loupe is a design-crate overlay — Cupertino
//! spawns it beside these handles in its text fields (WP-21-3/CUP-17)
//! feeding it the same endpoint geometry this module resolves.
//! The handle glyph itself is a simplified round knob, not Flutter's
//! teardrop; hosts restyle it through the plain `Node` /
//! `BackgroundColor` components on the spawned entities.
//!
//! Positioning follows WP-7's metrics first
//! ([`TextLayoutMetrics`](super::TextLayoutMetrics) over the shaped
//! `ComputedTextBlock`, glyph-accurate per line) and falls back to
//! the `TextLayoutInfo` glyph centres (proportional ordinal mapping,
//! the same approximation the glyph hit-test documents) when no
//! shaped block is available yet. Design crates whose handles live
//! outside the text node (Md3) position through
//! [`selection_handle_insets`] from their own paint pass and register
//! their own drag observer; the foundation drag observer here only
//! acts on owners carrying a `SelectableTextState`.

use super::selectable_text::{SelectableTextState, resolved_text_entity, selectable_text_hit};
use crate::numeric::{f32_to_usize, usize_to_f32};
use crate::text_edit_selection::TextAffinity;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::picking::events::PointerDrag;
use bevy::prelude::Visibility;
use bevy::text::TextLayoutInfo;
use bevy::ui::{
    BackgroundColor, BorderRadius, ComputedNode, Node, PositionType, UiGlobalTransform, Val,
};

/// Edge length of a selection handle knob in logical pixels.
///
/// Flutter's handle paint is a themed teardrop sized by the
/// platform's selection style (`text_selection.dart:553-590`); the
/// simplified round knob here uses one constant everywhere so design
/// crates position identically.
pub const SELECTION_HANDLE_SIZE_DP: f32 = 14.0;

/// Default knob fill for [`spawn_selection_handles`].
///
/// A neutral accent blue (the Cupertino `selection_handle_color`
/// default is system blue); design crates override the
/// `BackgroundColor` on the spawned entities with their theme token.
pub const SELECTION_HANDLE_DEFAULT_COLOR: Color = Color::srgb(0.13, 0.47, 0.95);

/// Which selection endpoint a [`SelectionHandle`] drags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SelectionHandleSide {
    /// The selection's start (visually leading) endpoint.
    Start,
    /// The selection's end (visually trailing) endpoint.
    End,
}

/// Marks one selection-handle node.
///
/// `owner` is the entity carrying the selection state (a
/// `SelectableTextState` root in the foundation, the text-field root
/// in Md3). The handle node itself is a plain absolutely-positioned
/// `Node` under whatever parent the spawner chose — a sibling of the
/// text node, never a child of a Bevy `Text` entity (whose children
/// must be `TextSpan`s).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectionHandle {
    /// Entity owning the selection this handle drags.
    pub owner: Entity,
    /// Which endpoint this handle drags.
    pub side: SelectionHandleSide,
}

/// Glyph-accurate position of one selection endpoint, in logical
/// pixels relative to the text layout's origin (the values a handle
/// node positions from; see [`selection_handle_insets`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelectionHandlePosition {
    /// Physical x of the endpoint's caret boundary.
    pub x: f32,
    /// Top of the endpoint's line.
    pub y: f32,
    /// Height of the endpoint's line.
    pub height: f32,
}

impl SelectionHandle {
    /// Creates a handle marker for `owner` at `side`.
    #[must_use]
    pub const fn new(owner: Entity, side: SelectionHandleSide) -> Self {
        Self { owner, side }
    }
}

/// Returns the layout scale factor dividing shaped-buffer
/// coordinates into logical pixels (`1.0` when absent/invalid).
fn layout_scale(layout: Option<&TextLayoutInfo>) -> f32 {
    let scale = layout.map_or(1.0, |layout| layout.scale_factor);
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Resolves one selection endpoint's position: the WP-7 metrics
/// snapshot when the caller shaped one, else the `TextLayoutInfo`
/// glyph-centre fallback.
///
/// `grapheme` is the endpoint in grapheme clusters and `affinity`
/// its caret affinity (start endpoints pass downstream, end
/// endpoints upstream, mirroring how selection rects resolve a
/// wrap boundary). Returns `None` when neither source carries
/// geometry (pre-layout hosts) — callers hide the handle then.
#[must_use]
pub fn selection_handle_position(
    metrics: Option<&super::TextLayoutMetrics>,
    layout: Option<&TextLayoutInfo>,
    grapheme: usize,
    affinity: TextAffinity,
    total_graphemes: usize,
) -> Option<SelectionHandlePosition> {
    let scale = layout_scale(layout);
    if let Some(position) = metrics.and_then(|metrics| metrics.caret_position(grapheme, affinity)) {
        let position = SelectionHandlePosition {
            x: position.x / scale,
            y: position.y / scale,
            height: position.height / scale,
        };
        return finite_position(position);
    }
    let layout = layout?;
    let glyphs = &layout.glyphs;
    if glyphs.is_empty() || total_graphemes == 0 || layout.size.x <= 0.0 || layout.size.y <= 0.0 {
        return None;
    }
    let count = glyphs.len();
    // Line height from the distinct shaped lines (the glyph
    // fallback's `height`); at least one line by construction.
    let mut line_count = 0_usize;
    let mut seen: Vec<u32> = Vec::new();
    for glyph in glyphs {
        if !seen.contains(&glyph.line_index) {
            seen.push(glyph.line_index);
            line_count += 1;
        }
    }
    let height = layout.size.y / usize_to_f32(line_count.max(1)) / scale;
    if grapheme >= total_graphemes {
        // Document end: just past the last glyph centre by half an
        // average advance (the glyph fallback's trailing edge).
        let last = glyphs.last()?;
        let half_advance = layout.size.x / usize_to_f32(count) * 0.5;
        let x = (last.position.x + half_advance) / scale;
        let y = height.mul_add(-0.5, last.position.y / scale);
        return finite_position(SelectionHandlePosition { x, y, height });
    }
    if grapheme == 0 {
        // Document start: half an average advance before the first
        // glyph centre (its leading edge in the proportional map).
        let first = glyphs.first()?;
        let half_advance = layout.size.x / usize_to_f32(count) * 0.5;
        let x = (first.position.x - half_advance) / scale;
        let y = height.mul_add(-0.5, first.position.y / scale);
        return finite_position(SelectionHandlePosition { x, y, height });
    }
    if count < 2 {
        let only = glyphs.first()?;
        let y = height.mul_add(-0.5, only.position.y / scale);
        return finite_position(SelectionHandlePosition {
            x: only.position.x / scale,
            y,
            height,
        });
    }
    // Proportional ordinal → midpoint between neighbouring glyph
    // centres (the inverse of the hit-test's centre counting).
    let ordinal = f32_to_usize(
        usize_to_f32(grapheme) * usize_to_f32(count) / usize_to_f32(total_graphemes) + 0.5,
    )
    .clamp(1, count - 1);
    let previous = glyphs[ordinal - 1].position;
    let next = glyphs[ordinal].position;
    let x = f32::midpoint(previous.x, next.x) / scale;
    let y = height.mul_add(-0.5, previous.y / scale);
    finite_position(SelectionHandlePosition { x, y, height })
}

/// Returns `Some(position)` when every component is finite.
fn finite_position(position: SelectionHandlePosition) -> Option<SelectionHandlePosition> {
    (position.x.is_finite() && position.y.is_finite() && position.height.is_finite())
        .then_some(position)
        .map(|position| SelectionHandlePosition {
            height: position.height.max(0.0),
            ..position
        })
}

/// Converts a handle [`SelectionHandlePosition`] into absolute
/// `left`/`top` insets centring a `size_dp` square knob on the
/// endpoint's line.
///
/// A non-finite or negative `size_dp` falls back to
/// [`SELECTION_HANDLE_SIZE_DP`].
#[must_use]
pub fn selection_handle_insets(position: SelectionHandlePosition, size_dp: f32) -> (f32, f32) {
    let size = if size_dp.is_finite() && size_dp >= 0.0 {
        size_dp
    } else {
        SELECTION_HANDLE_SIZE_DP
    };
    let half = size * 0.5;
    (
        position.x - half,
        position.height.mul_add(0.5, position.y - half),
    )
}

/// Spawns the start/end handle knobs under `parent` for `owner` and
/// returns `(start, end)`.
///
/// Each knob is an absolutely-positioned round `Node` starting
/// hidden; the owner's paint sync positions and shows it while a
/// selection is active. The foundation drag observer is registered
/// on both: it moves a `SelectableTextState` endpoint on `owner`
/// (a no-op for design-crate owners, which register their own
/// observer for their state type).
pub fn spawn_selection_handles(
    commands: &mut Commands,
    parent: Entity,
    owner: Entity,
) -> (Entity, Entity) {
    let mut spawn_side = |side: SelectionHandleSide| {
        commands
            .spawn((
                SelectionHandle::new(owner, side),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(SELECTION_HANDLE_SIZE_DP),
                    height: Val::Px(SELECTION_HANDLE_SIZE_DP),
                    border_radius: BorderRadius::all(Val::Px(SELECTION_HANDLE_SIZE_DP * 0.5)),
                    ..Node::default()
                },
                BackgroundColor(SELECTION_HANDLE_DEFAULT_COLOR),
                Visibility::Hidden,
                ChildOf(parent),
            ))
            .observe(on_selection_handle_drag)
            .id()
    };
    let start = spawn_side(SelectionHandleSide::Start);
    let end = spawn_side(SelectionHandleSide::End);
    (start, end)
}

/// Foundation handle drag: moves the dragged endpoint of the
/// owner's [`SelectableTextState`] to the grapheme under the
/// pointer (via the shared glyph hit-test). Owners without that
/// component (Md3 fields) are left to their own drag observer.
fn on_selection_handle_drag(
    drag: On<PointerDrag>,
    handles: Query<&SelectionHandle>,
    mut states: Query<&mut SelectableTextState>,
    layouts: Query<(
        Entity,
        Option<&TextLayoutInfo>,
        Option<&ComputedNode>,
        Option<&UiGlobalTransform>,
    )>,
) {
    let Ok(handle) = handles.get(drag.entity) else {
        return;
    };
    let (owner, side) = (handle.owner, handle.side);
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if !state.can_select() {
            return;
        }
        let text_entity = resolved_text_entity(owner, state);
        let Ok((_, layout, computed, transform)) = layouts.get(text_entity) else {
            return;
        };
        let (Some(layout), Some(computed), Some(transform)) = (layout, computed, transform) else {
            return;
        };
        selectable_text_hit(state, layout, computed, transform, drag.pointer.position)
    };
    let Some(hit) = hit else {
        return;
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.move_selection_endpoint(side, hit.grapheme, hit.affinity);
    }
}

/// Whether `target` is a selection-handle node (pointer presses and
/// drags landing on a handle belong to the handle, not to the text
/// under it).
#[must_use]
pub fn is_selection_handle(target: Entity, handles: &Query<&SelectionHandle>) -> bool {
    handles.contains(target)
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::float_cmp_const,
        clippy::suboptimal_flops,
        reason = "exact fixture positions asserted against the helpers"
    )]
    use super::{
        SELECTION_HANDLE_SIZE_DP, SelectionHandlePosition, selection_handle_insets,
        selection_handle_position,
    };
    use crate::display::text_layout_metrics::{
        TextLayoutCluster, TextLayoutLine, TextLayoutMetrics,
    };
    use crate::text_edit_selection::TextAffinity;
    use bevy::asset::AssetId;
    use bevy::math::{Rect, Vec2};
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};

    /// One cluster per grapheme in `word`, `advance` wide from `left`.
    fn cluster(grapheme: usize, x: f32) -> TextLayoutCluster {
        TextLayoutCluster {
            grapheme_start: grapheme,
            grapheme_end: grapheme + 1,
            x,
            advance: 10.0,
            rtl: false,
            is_space: false,
        }
    }

    fn two_line_metrics() -> TextLayoutMetrics {
        let line = |start: usize, top: f32| TextLayoutLine {
            grapheme_start: start,
            grapheme_end: start + 4,
            top,
            height: 20.0,
            left: 0.0,
            hard_break: false,
            clusters: (0..4)
                .map(|i| cluster(start + i, crate::numeric::usize_to_f32(i) * 10.0))
                .collect(),
        };
        TextLayoutMetrics::new(vec![line(0, 0.0), line(4, 20.0)])
    }

    /// Synthetic 11-glyph single-line layout, centres at 5/15/.../105
    /// in a 110x20 box (the Cupertino/Md3 pointer fixture).
    fn line_layout() -> TextLayoutInfo {
        TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..11)
                .map(|index| PositionedGlyph {
                    position: Vec2::new((crate::numeric::usize_to_f32(index) + 0.5) * 10.0, 10.0),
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
            size: Vec2::new(110.0, 20.0),
            ..TextLayoutInfo::default()
        }
    }

    // WP-11/M02 (Flutter `widgets/text_selection.dart:553-590`):
    // positions come from the shaped metrics when present — the
    // endpoint's line top/height ride along for handle centring.
    #[test]
    fn metrics_position_wins_and_scales_to_logical_pixels() {
        let metrics = two_line_metrics();
        // Grapheme 6 = third grapheme of line 1 (x=20, top 20).
        let position =
            selection_handle_position(Some(&metrics), None, 6, TextAffinity::Downstream, 8)
                .expect("metrics present");
        assert_eq!(
            (position.x, position.y, position.height),
            (20.0, 20.0, 20.0)
        );
        // A 2x layout scale divides buffer coordinates down.
        let mut scaled = line_layout();
        scaled.scale_factor = 2.0;
        let position = selection_handle_position(
            Some(&metrics),
            Some(&scaled),
            6,
            TextAffinity::Downstream,
            8,
        )
        .expect("metrics present");
        assert_eq!(position.x, 10.0);
    }

    // WP-11/M02 fallback: without metrics the glyph centres map
    // proportionally — grapheme 6 of 11 lands between centres 55
    // and 65 (x=60), on the single 20px line.
    #[test]
    fn glyph_fallback_maps_proportionally_and_clamps_the_end() {
        let layout = line_layout();
        let mid = selection_handle_position(None, Some(&layout), 6, TextAffinity::Downstream, 11)
            .expect("glyphs present");
        assert_eq!((mid.x, mid.y, mid.height), (60.0, 0.0, 20.0));
        let start = selection_handle_position(None, Some(&layout), 0, TextAffinity::Downstream, 11)
            .expect("glyphs present");
        assert_eq!(
            start.x, 0.0,
            "grapheme 0 sits half an advance before the first centre"
        );
        let end = selection_handle_position(None, Some(&layout), 11, TextAffinity::Downstream, 11)
            .expect("glyphs present");
        assert_eq!(
            end.x, 110.0,
            "the end sits one half-advance past the last centre"
        );
        assert_eq!(
            selection_handle_position(None, None, 0, TextAffinity::Downstream, 11),
            None
        );
    }

    #[test]
    fn insets_centre_the_knob_on_the_endpoint_line() {
        let position = SelectionHandlePosition {
            x: 60.0,
            y: 20.0,
            height: 20.0,
        };
        let (left, top) = selection_handle_insets(position, SELECTION_HANDLE_SIZE_DP);
        assert_eq!(left, 60.0 - SELECTION_HANDLE_SIZE_DP * 0.5);
        assert_eq!(top, 20.0 + 10.0 - SELECTION_HANDLE_SIZE_DP * 0.5);
        // Invalid sizes fall back to the default knob.
        assert_eq!(
            selection_handle_insets(position, f32::NAN),
            (left, top),
            "NaN size reads as the default"
        );
    }
}

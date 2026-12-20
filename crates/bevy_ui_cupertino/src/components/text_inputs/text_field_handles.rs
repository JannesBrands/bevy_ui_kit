//! Cupertino selection handles (teardrops) for text and search
//! fields (WP-19-1/CUP-18).
//!
//! Flutter paints two handles at the endpoints of a live selection
//! (`cupertino/text_selection.dart:26-55,72-180`): a 12 dp ball
//! (radius 6, `_kSelectionHandleRadius`) with a 2 dp stem dropping
//! from it (the stem rect starts `2 × radius − overlap` below the
//! top, overlapping the ball by
//! `_kSelectionHandleOverlap = 1.5`). The handle box is
//! `12 × (lineHeight + 10.5)` ([`cupertino_selection_handle_size`],
//! `getHandleSize`, `text_selection.dart:75-80`); the left/start
//! handle stands unflipped with its ball above the line, the
//! right/end handle is rotated by π so its ball hangs below the
//! line (`buildHandle`, `text_selection.dart:137-146`). On iOS the
//! handle kinds follow the field's direction rather than each
//! endpoint's own box direction (`text_selection.dart:558-592`), and
//! a collapsed selection shows no handles at all — the field hides
//! them unless the selection is live and was not keyboard-driven
//! (`_shouldShowSelectionHandles`, `cupertino/text_field.dart:1198-1224`).
//!
//! `bevy_ui` has no custom-painter path for the teardrop outline, so
//! the handle is composed from plain `bevy_ui` nodes under the
//! field's stack (the `super::text_field_stack` slot, next to the
//! caret): a round ball node and a stem rect node carrying the
//! theme's `selectionHandleColor`. The root carries the foundation
//! [`SelectionHandle`] marker (shared handle identity, so the usual
//! `is_selection_handle` guards recognise it) plus
//! [`CupertinoTextFieldSelectionHandle`]; the drag observer moves
//! the dragged endpoint through the pointer glyph hit-test
//! (`super::text_field_pointer`). Positioning and visibility are
//! owned by the caret-scroll pass
//! (`super::text_field_scroll::sync_text_field_caret_scroll_system`),
//! which already derives endpoint glyph geometry from the value's
//! `TextLayoutInfo`; the pure geometry below mirrors Flutter's
//! `getHandleSize`/`getHandleAnchor` exactly.
//!
//! The 150 ms fade Flutter applies to handle visibility
//! (`SelectionOverlay.fadeDuration`, `widgets/text_selection.dart:1602`)
//! is not reproduced: handles toggle with their `Node.display`,
//! like the caret's blink visibility.

use super::text_field_pointer::{
    on_text_field_magnifier_cancel, on_text_field_magnifier_drag_end,
    on_text_field_selection_handle_drag,
};
use super::{
    BackgroundColor, BorderRadius, ChildOf, Color, Commands, Component, CupertinoThemeData,
    Display, Entity, Node, Pickable, PositionType, TEXT_FIELD_LINE_HEIGHT_FACTOR,
    TEXT_SELECTION_HANDLE_HALF_STROKE_DP, TEXT_SELECTION_HANDLE_OVERLAP_DP,
    TEXT_SELECTION_HANDLE_RADIUS_DP, UiTransform, Val,
};
use bevy::math::Rot2;
use bevy_ui_foundation::{SelectionHandle, SelectionHandleSide};

/// Which painted shape a Cupertino selection handle takes, mirroring
/// Flutter's `TextSelectionHandleType` (`text_selection.dart:104-180`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoSelectionHandleKind {
    /// Ball above the line, stem dropping to the line's bottom
    /// (Flutter `left`).
    Left,
    /// The left shape rotated by π: ball below the line, stem
    /// rising to the line's top (Flutter `right`).
    Right,
    /// Invisible 12 dp box (`collapsed`): reserved so the anchor
    /// maths stays total, never painted by the Cupertino fields
    /// (iOS hides handles for collapsed selections).
    Collapsed,
}

impl CupertinoSelectionHandleKind {
    /// The endpoint kind for a handle `side` in a field with the
    /// given writing direction: iOS follows the field direction
    /// for both handles (`text_selection.dart:558-592` — start takes
    /// the direction's first kind, end the opposite).
    #[must_use]
    pub const fn for_side(side: SelectionHandleSide, rtl: bool) -> Self {
        match (side, rtl) {
            (SelectionHandleSide::Start, false) | (SelectionHandleSide::End, true) => Self::Left,
            (SelectionHandleSide::Start, true) | (SelectionHandleSide::End, false) => Self::Right,
            _ => Self::Collapsed,
        }
    }

    /// Whether the painted shape is the π-rotated form (Flutter
    /// wraps the `right` handle in a `rotateZ(π)` transform,
    /// `text_selection.dart:140-146`).
    #[must_use]
    pub const fn is_flipped(self) -> bool {
        matches!(self, Self::Right)
    }

    /// Anchor point inside the handle box, in logical pixels from
    /// the box's top-left (Flutter `getHandleAnchor`,
    /// `text_selection.dart:158-179`): the point that sits on the
    /// selection endpoint (the bottom of the endpoint's line).
    #[must_use]
    pub fn anchor(self, text_line_height_dp: f32) -> (f32, f32) {
        let (width, height) = cupertino_selection_handle_size(text_line_height_dp);
        let line = sanitized_line_height(text_line_height_dp);
        let half_width = width * 0.5;
        match self {
            // Bottom centre of the box.
            Self::Left => (half_width, height),
            // Near the top of the circle after the flip (the stem
            // end that reaches the line's top edge). Flutter writes
            // `handleHeight − 2·radius + overlap`, which is exactly
            // the line height given the box height above.
            Self::Right => (half_width, line),
            // Centred on the line:
            // `lineHeight + (handleHeight − lineHeight) / 2`.
            Self::Collapsed => (half_width, f32::midpoint(height, line)),
        }
    }
}

/// Handle box size for a text line height, in logical pixels.
///
/// `12 × (lineHeight + 12 − 1.5)` (Flutter `getHandleSize`,
/// `text_selection.dart:75-80`). A non-finite or negative line
/// height reads as `0` (the box keeps its ball-plus-overlap height).
#[must_use]
pub fn cupertino_selection_handle_size(text_line_height_dp: f32) -> (f32, f32) {
    let width = 2.0 * TEXT_SELECTION_HANDLE_RADIUS_DP;
    let height =
        sanitized_line_height(text_line_height_dp) + (width - TEXT_SELECTION_HANDLE_OVERLAP_DP);
    (width, height)
}

/// Absolute `left`/`top` insets placing a handle on its endpoint.
///
/// The endpoint point is the bottom of the endpoint's line at the
/// endpoint's x (Flutter `getEndpointsForSelection` returns
/// `boxes.bottom` points, `rendering/editable.dart:1745-1754`; the
/// follower offset is `-handleAnchor`,
/// `widgets/text_selection.dart:2124-2128`).
#[must_use]
pub fn cupertino_selection_handle_insets(
    kind: CupertinoSelectionHandleKind,
    endpoint_dp: (f32, f32),
    text_line_height_dp: f32,
) -> (f32, f32) {
    let (anchor_x, anchor_y) = kind.anchor(text_line_height_dp);
    (endpoint_dp.0 - anchor_x, endpoint_dp.1 - anchor_y)
}

/// Sanitizes a line height for the handle geometry (non-finite or
/// negative → `0`).
fn sanitized_line_height(text_line_height_dp: f32) -> f32 {
    if text_line_height_dp.is_finite() && text_line_height_dp > 0.0 {
        text_line_height_dp
    } else {
        0.0
    }
}

/// One selection-handle root of a text or search field (WP-19-1).
///
/// The root is an absolute node in the field's stack sized by
/// [`cupertino_selection_handle_size`]; its ball/stem children
/// ([`CupertinoTextFieldSelectionHandlePart`]) paint the teardrop.
/// The paint pass in `super::text_field_scroll` positions it from
/// the selection endpoint glyphs and toggles its display with
/// `CupertinoTextFieldState::should_show_selection_handles`;
/// dragging it moves its endpoint (see
/// `super::text_field_pointer`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldSelectionHandle {
    /// Owning text field root.
    pub owner: Entity,
    /// Which selection endpoint this handle drags.
    pub side: SelectionHandleSide,
}

/// Painted part (ball or stem) of a [`CupertinoTextFieldSelectionHandle`].
///
/// Parts are `Pickable::IGNORE` children of the handle root; the
/// caret-scroll pass keeps their `BackgroundColor` on the theme's
/// resolved `selectionHandleColor`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextFieldSelectionHandlePart {
    /// Owning text field root.
    pub owner: Entity,
}

/// Spawns the start/end teardrop handles under `stack` for `owner`
/// and returns `(start, end)`.
///
/// Both roots start hidden (`Display::None`); the caret-scroll pass
/// shows and positions them while a selection is live. The initial
/// box derives from the nominal line height at `font_size_dp`
/// (`font × TEXT_FIELD_LINE_HEIGHT_FACTOR`); the pass re-derives it
/// from the laid-out line height every frame, so text scaling
/// reaches the handles. Each root also carries the foundation
/// [`SelectionHandle`] marker and the handle-drag observer.
pub(super) fn spawn_selection_handles(
    commands: &mut Commands,
    stack: Entity,
    owner: Entity,
    theme: &CupertinoThemeData,
    font_size_dp: f32,
) -> (Entity, Entity) {
    let line_height_dp = font_size_dp * TEXT_FIELD_LINE_HEIGHT_FACTOR;
    let (width, height) = cupertino_selection_handle_size(line_height_dp);
    let color = theme.resolved_selection_handle_color();
    let mut spawn_side = |side: SelectionHandleSide| {
        let root = commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(width),
                    height: Val::Px(height),
                    flex_shrink: 0.0,
                    display: Display::None,
                    ..Node::default()
                },
                UiTransform::default(),
                BackgroundColor(Color::NONE),
                CupertinoTextFieldSelectionHandle { owner, side },
                SelectionHandle::new(owner, side),
                ChildOf(stack),
            ))
            .observe(on_text_field_selection_handle_drag)
            // WP-21-3/CUP-17: handle drags drive the magnifier;
            // its end/cancel hides it here (the surface-level
            // drag-end observer never sees a handle drag, which
            // stops propagation).
            .observe(on_text_field_magnifier_drag_end)
            .observe(on_text_field_magnifier_cancel)
            .id();
        spawn_teardrop_parts(commands, root, owner, color, height);
        root
    };
    let start = spawn_side(SelectionHandleSide::Start);
    let end = spawn_side(SelectionHandleSide::End);
    (start, end)
}

/// Spawns the ball and stem painting `height`-tall handle `root`
/// (Flutter `_CupertinoTextSelectionHandlePainter`,
/// `text_selection.dart:32-51`: oval centred at `(radius, radius)`,
/// rect from `(radius − halfStroke, 2·radius − overlap)` to
/// `(radius + halfStroke, size.height)`).
fn spawn_teardrop_parts(
    commands: &mut Commands,
    root: Entity,
    owner: Entity,
    color: Color,
    height_dp: f32,
) {
    let radius = TEXT_SELECTION_HANDLE_RADIUS_DP;
    let diameter = 2.0 * radius;
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(diameter),
            height: Val::Px(diameter),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(Val::Px(radius)),
            ..Node::default()
        },
        BackgroundColor(color),
        CupertinoTextFieldSelectionHandlePart { owner },
        Pickable::IGNORE,
        ChildOf(root),
    ));
    let stem_top = diameter - TEXT_SELECTION_HANDLE_OVERLAP_DP;
    let stem_height = (height_dp - stem_top).max(0.0);
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(radius - TEXT_SELECTION_HANDLE_HALF_STROKE_DP),
            top: Val::Px(stem_top),
            width: Val::Px(2.0 * TEXT_SELECTION_HANDLE_HALF_STROKE_DP),
            height: Val::Px(stem_height),
            flex_shrink: 0.0,
            ..Node::default()
        },
        BackgroundColor(color),
        CupertinoTextFieldSelectionHandlePart { owner },
        Pickable::IGNORE,
        ChildOf(root),
    ));
}

/// π-rotation for a flipped handle root, identity otherwise
/// (Flutter `rotateZ(π)`, `text_selection.dart:140-146`).
#[must_use]
pub(super) fn handle_rotation(kind: CupertinoSelectionHandleKind) -> Rot2 {
    if kind.is_flipped() {
        Rot2::radians(core::f32::consts::PI)
    } else {
        Rot2::IDENTITY
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::super::{
        CupertinoSearchTextField, CupertinoTextDirection, CupertinoTextField,
        CupertinoTextFieldState, CupertinoTextFieldValueText, CupertinoThemeData,
    };
    use super::*;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::ecs::hierarchy::Children;
    use bevy::math::{Rect, Vec2};
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::ui::ComputedNode;
    use bevy::ui::UiTransform as UiTransformComponent;

    /// closeness assert for the non-binary-exact Flutter decimals
    /// (20.4 = 17 pt × 1.2 line factor).
    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.0001,
            "{actual} should be within tolerance of {expected}"
        );
    }

    // CUP-18 geometry (Flutter `cupertino/text_selection.dart:17-19,
    // 33,75-80`): radius 6, overlap 1.5, box 12 × (lineHeight + 10.5).
    #[test]
    fn handle_size_follows_flutter_get_handle_size() {
        assert_eq!(cupertino_selection_handle_size(20.0), (12.0, 30.5));
        let (width, height) = cupertino_selection_handle_size(20.4);
        assert_close(width, 12.0);
        assert_close(height, 30.9);
        // Degenerate line heights keep the ball-plus-overlap box.
        assert_eq!(cupertino_selection_handle_size(0.0), (12.0, 10.5));
        assert_eq!(cupertino_selection_handle_size(f32::NAN), (12.0, 10.5));
        assert_eq!(cupertino_selection_handle_size(-4.0), (12.0, 10.5));
    }

    // Anchors (`text_selection.dart:158-179`): left = bottom centre,
    // right = bottom − (2r − overlap) = the line height, collapsed =
    // centred on the line.
    #[test]
    fn handle_anchors_follow_flutter_get_handle_anchor() {
        assert_eq!(CupertinoSelectionHandleKind::Left.anchor(20.0), (6.0, 30.5));
        assert_eq!(
            CupertinoSelectionHandleKind::Right.anchor(20.0),
            (6.0, 20.0)
        );
        assert_eq!(
            CupertinoSelectionHandleKind::Collapsed.anchor(20.0),
            (6.0, 25.25)
        );
    }

    #[test]
    fn handle_insets_place_the_anchor_on_the_endpoint() {
        // Endpoint at the bottom of a 20 dp line whose bottom sits
        // at y=47: left handle rises 10.5 above the line top, the
        // flipped right handle starts exactly at the line top.
        let line_height = 20.0;
        let endpoint = (100.0, 47.0);
        assert_eq!(
            cupertino_selection_handle_insets(
                CupertinoSelectionHandleKind::Left,
                endpoint,
                line_height
            ),
            (94.0, 16.5)
        );
        assert_eq!(
            cupertino_selection_handle_insets(
                CupertinoSelectionHandleKind::Right,
                endpoint,
                line_height
            ),
            (94.0, 27.0)
        );
    }

    // iOS follows the field direction for both handles
    // (`text_selection.dart:558-592`).
    #[test]
    fn handle_kind_follows_field_direction() {
        use CupertinoSelectionHandleKind::{Left, Right};
        assert_eq!(
            CupertinoSelectionHandleKind::for_side(SelectionHandleSide::Start, false),
            Left
        );
        assert_eq!(
            CupertinoSelectionHandleKind::for_side(SelectionHandleSide::End, false),
            Right
        );
        assert_eq!(
            CupertinoSelectionHandleKind::for_side(SelectionHandleSide::Start, true),
            Right
        );
        assert_eq!(
            CupertinoSelectionHandleKind::for_side(SelectionHandleSide::End, true),
            Left
        );
        assert!(Right.is_flipped());
        assert!(!Left.is_flipped());
        assert_eq!(handle_rotation(Right), Rot2::radians(core::f32::consts::PI));
        assert_eq!(handle_rotation(Left), Rot2::IDENTITY);
    }

    fn handles_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        app
    }

    /// Synthetic one-line layout: `count` glyph centres `step` px
    /// apart in a `count × step` by `line_height` box (reversed x
    /// for RTL), mirroring the caret-scroll fixtures.
    fn synthetic_layout(count: usize, step: f32, line_height: f32, rtl: bool) -> TextLayoutInfo {
        let glyphs = (0..count)
            .map(|index| {
                let along =
                    (crate::u32_to_f32(u32::try_from(index).unwrap_or(u32::MAX)) + 0.5) * step;
                let x = if rtl {
                    crate::u32_to_f32(u32::try_from(count).unwrap_or(u32::MAX))
                        .mul_add(step, -along)
                } else {
                    along
                };
                PositionedGlyph {
                    position: Vec2::new(x, line_height * 0.5),
                    atlas_info: GlyphAtlasInfo {
                        texture: AssetId::default(),
                        rect: Rect::new(0.0, 0.0, step, line_height),
                        offset: Vec2::ZERO,
                        is_alpha_mask: false,
                    },
                    section_index: 0,
                    line_index: 0,
                }
            })
            .collect();
        TextLayoutInfo {
            scale_factor: 1.0,
            glyphs,
            size: Vec2::new(
                crate::u32_to_f32(u32::try_from(count).unwrap_or(u32::MAX)) * step,
                line_height,
            ),
            ..TextLayoutInfo::default()
        }
    }

    fn find_handles(app: &mut App) -> Vec<(Entity, SelectionHandleSide)> {
        let mut query = app
            .world_mut()
            .query::<(Entity, &CupertinoTextFieldSelectionHandle)>();
        let mut handles: Vec<_> = query
            .iter(app.world())
            .map(|(entity, handle)| (entity, handle.side))
            .collect();
        handles.sort_by_key(|(_, side)| match side {
            SelectionHandleSide::Start => 0,
            SelectionHandleSide::End => 1,
            _ => 2,
        });
        handles
    }

    fn find_one<T: Component>(app: &mut App) -> Entity {
        let mut query = app.world_mut().query::<(Entity, &T)>();
        query
            .iter(app.world())
            .next()
            .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
    }

    /// CUP-18: a focused field with a live selection shows both
    /// teardrops on their endpoints (ball above the start, flipped
    /// ball below the end in LTR); collapsed or keyboard-driven
    /// selections hide them.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive spawn/paint/collapse/keyboard-show scenario"
    )]
    fn handles_show_on_selection_endpoints_and_hide_when_collapsed_or_keyboard() {
        let mut app = handles_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();

        let handles = find_handles(&mut app);
        assert_eq!(handles.len(), 2, "start and end handles spawn");
        let (start_handle, end_handle) = (handles[0].0, handles[1].0);
        // The foundation marker rides along (shared handle identity).
        assert!(app.world().get::<SelectionHandle>(start_handle).is_some());
        // Hidden until a selection is live.
        assert_eq!(
            app.world().get::<Node>(start_handle).unwrap().display,
            Display::None
        );

        // Teardrop parts: ball (12 × 12, radius 6) then stem
        // (2 wide at x=5, from y=10.5), both painted with the
        // theme selection handle colour.
        let children = app.world().get::<Children>(start_handle).unwrap();
        let parts: Vec<Entity> = children.iter().copied().collect();
        assert_eq!(parts.len(), 2, "ball + stem paint the teardrop");
        let ball = app.world().get::<Node>(parts[0]).unwrap().clone();
        assert_eq!(ball.width, Val::Px(12.0));
        assert_eq!(ball.height, Val::Px(12.0));
        assert_eq!(ball.border_radius, BorderRadius::all(Val::Px(6.0)));
        let stem = app.world().get::<Node>(parts[1]).unwrap().clone();
        assert_eq!(stem.left, Val::Px(5.0));
        assert_eq!(stem.top, Val::Px(10.5));
        assert_eq!(stem.width, Val::Px(2.0));
        let expected_color = theme.resolved_selection_handle_color();
        assert_eq!(
            app.world().get::<BackgroundColor>(parts[0]).unwrap().0,
            expected_color
        );

        // Deterministic layout (11 glyphs × 10 px, 20 dp line),
        // selection (2, 6), focused: boundaries at x=20 and x=60,
        // value inset 7 on every side (TEXT_FIELD_PADDING_DP).
        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        app.world_mut().entity_mut(value).insert((
            synthetic_layout(11, 10.0, 20.0, false),
            ComputedNode {
                size: Vec2::new(110.0, 20.0),
                content_size: Vec2::new(110.0, 20.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
        ));
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.set_selection(2, 6);
        }
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let start_node = app.world().get::<Node>(start_handle).unwrap().clone();
        assert_eq!(start_node.display, Display::Flex);
        // Left anchor (6, 30.5) on endpoint (7+20, 7+20): the ball
        // hangs 10.5 above the line top (y = 27 − 30.5 = −3.5).
        assert_eq!(start_node.left, Val::Px(21.0));
        assert_eq!(start_node.top, Val::Px(-3.5));
        assert_eq!(start_node.width, Val::Px(12.0));
        assert_eq!(start_node.height, Val::Px(30.5));
        assert_eq!(
            app.world()
                .get::<UiTransformComponent>(start_handle)
                .unwrap()
                .rotation,
            Rot2::IDENTITY
        );

        let end_node = app.world().get::<Node>(end_handle).unwrap().clone();
        assert_eq!(end_node.display, Display::Flex);
        // Right anchor (6, 20) on endpoint (7+60, 27): the flipped
        // handle starts at the line top (y=7), ball below the line.
        assert_eq!(end_node.left, Val::Px(61.0));
        assert_eq!(end_node.top, Val::Px(7.0));
        assert_eq!(
            app.world()
                .get::<UiTransformComponent>(end_handle)
                .unwrap()
                .rotation,
            Rot2::radians(core::f32::consts::PI)
        );

        // Collapsed selection: iOS shows no handles.
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.set_cursor(6);
        }
        app.update();
        assert_eq!(
            app.world().get::<Node>(start_handle).unwrap().display,
            Display::None
        );
        assert_eq!(
            app.world().get::<Node>(end_handle).unwrap().display,
            Display::None
        );

        // Keyboard-driven selection: hidden until a pointer change.
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.set_selection(2, 6);
            state.selection_from_keyboard = true;
        }
        app.update();
        assert_eq!(
            app.world().get::<Node>(start_handle).unwrap().display,
            Display::None,
            "keyboard selections show no handles (text_field.dart:1211)"
        );
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.selection_from_keyboard = false;
        }
        app.update();
        assert_eq!(
            app.world().get::<Node>(start_handle).unwrap().display,
            Display::Flex
        );

        // Focus loss hides them again.
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .clear();
        app.update();
        assert_eq!(
            app.world().get::<Node>(end_handle).unwrap().display,
            Display::None
        );
    }

    /// CUP-18/RTL: the handle kinds follow the field direction, so
    /// in RTL the start handle is the flipped form and the end
    /// handle the upright form (`text_selection.dart:584-591`).
    #[test]
    fn rtl_handles_swap_flips() {
        let mut app = handles_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .text_direction(CupertinoTextDirection::Rtl)
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let handles = find_handles(&mut app);
        let (start_handle, end_handle) = (handles[0].0, handles[1].0);

        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        app.world_mut().entity_mut(value).insert((
            synthetic_layout(11, 10.0, 20.0, true),
            ComputedNode {
                size: Vec2::new(110.0, 20.0),
                content_size: Vec2::new(110.0, 20.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
        ));
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.set_selection(2, 6);
        }
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        // RTL boundaries mirror to x=90 (grapheme 2) and x=50
        // (grapheme 6); start is flipped (top = line top), end is
        // upright (top = line top − 10.5).
        let start_node = app.world().get::<Node>(start_handle).unwrap().clone();
        assert_eq!(start_node.left, Val::Px(91.0));
        assert_eq!(start_node.top, Val::Px(7.0));
        assert_eq!(
            app.world()
                .get::<UiTransformComponent>(start_handle)
                .unwrap()
                .rotation,
            Rot2::radians(core::f32::consts::PI)
        );
        let end_node = app.world().get::<Node>(end_handle).unwrap().clone();
        assert_eq!(end_node.left, Val::Px(51.0));
        assert_eq!(end_node.top, Val::Px(-3.5));
        assert_eq!(
            app.world()
                .get::<UiTransformComponent>(end_handle)
                .unwrap()
                .rotation,
            Rot2::IDENTITY
        );
    }

    /// CUP-18: dragging a handle moves only its endpoint (the
    /// surface drag extension must not also run).
    #[test]
    fn dragging_a_handle_moves_only_its_endpoint() {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::{Pointer, PointerDrag};
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy::ui::UiGlobalTransform;

        let mut app = handles_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let handles = find_handles(&mut app);
        let (start_handle, end_handle) = (handles[0].0, handles[1].0);

        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
        app.world_mut().entity_mut(value).insert((
            synthetic_layout(11, 10.0, 20.0, false),
            ComputedNode {
                size: Vec2::new(110.0, 20.0),
                content_size: Vec2::new(110.0, 20.0),
                inverse_scale_factor: 1.0,
                ..ComputedNode::default()
            },
            UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0)),
        ));
        {
            let mut state = app
                .world_mut()
                .get_mut::<CupertinoTextFieldState>(root)
                .unwrap();
            state.set_selection(2, 6);
        }
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.update();

        let pointer = |position: Vec2| {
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
        };
        let _hit = HitData::new(value, 0.0, None, None);

        // Drag the start handle to x=48 (five glyph centres left of
        // the pointer): only the start moves, (2, 6) → (5, 6). The
        // surface extension would have produced (2, 5) instead.
        app.world_mut().trigger(PointerDrag {
            entity: start_handle,
            pointer: pointer(Vec2::new(48.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(28.0, 0.0),
            delta: Vec2::new(28.0, 0.0),
        });
        app.update();
        let state = app.world().get::<CupertinoTextFieldState>(root).unwrap();
        assert_eq!(state.selection_range(), Some((5, 6)));

        // Drag the end handle to x=98 (ten centres left): (5, 10).
        app.world_mut().trigger(PointerDrag {
            entity: end_handle,
            pointer: pointer(Vec2::new(98.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(50.0, 0.0),
            delta: Vec2::new(50.0, 0.0),
        });
        app.update();
        let state = app.world().get::<CupertinoTextFieldState>(root).unwrap();
        assert_eq!(state.selection_range(), Some((5, 10)));
    }

    /// CUP-18: search fields share the stacked slot, so they spawn
    /// the same handle pair as text fields.
    #[test]
    fn search_field_spawns_selection_handles() {
        let mut app = handles_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoSearchTextField::new()
                .query("do")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let handles = find_handles(&mut app);
        assert_eq!(handles.len(), 2);
        for (entity, _) in &handles {
            assert_eq!(
                app.world()
                    .get::<CupertinoTextFieldSelectionHandle>(*entity)
                    .unwrap()
                    .owner,
                root
            );
        }
    }
}

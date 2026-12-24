//! Pointer caret/selection placement for Cupertino text fields and search
//! fields: presses place the caret under the pointer (double-press selects
//! the word), drags extend the selection, and secondary presses open the
//! selection toolbar. Extracted from `text_field.rs`.
//!
//! WP-11/A-03: these observers write the controller state in both
//! pipeline modes (the press lands on the pickable surface, while the
//! native value entity is `Pickable::IGNORE` inside the stack, so
//! upstream's own pointer observer never sees it).
//!
//! In native mode the press also focuses the field — the native sync's
//! focus redirect then moves `InputFocus` onto the value entity — and
//! the push phase forwards the placed caret/selection into the native
//! editor, whose layout paints caret and selection from there on.

use super::text_field::focus_text_field;
use super::text_field_magnifier::{hide_magnifier_for_owner, note_magnifier_gesture};
use super::text_field_paint::value_text_segments;
use super::toolbar_lifecycle::{
    CupertinoDesktopTextSelectionMenuOpen, CupertinoTextSelectionToolbarDismissed,
};
use super::{
    Commands, CupertinoNativeTextInput, CupertinoTapOutside, CupertinoTextFieldSelectionHandle,
    CupertinoTextFieldState, CupertinoTextFieldSurface, CupertinoTextFieldValueText,
    CupertinoTextMagnifier, CupertinoTextSelectionToolbarRoot, Entity, InputFocus, On, Query,
    ResMut,
};
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::SystemParam;
use bevy::math::Vec2;
use bevy::picking::events::{PointerCancel, PointerDrag, PointerDragEnd, PointerPress};
use bevy::picking::pointer::PointerButton;
use bevy::text::TextLayoutInfo;
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy_ui_foundation::numeric::positive_or;
use bevy_ui_foundation::text::grapheme_count;
use bevy_ui_foundation::{
    PointerSpace, SelectionHandle, TextGlyphHit, grapheme_hit_at_pointer, is_selection_handle,
    text_layout_pointer_position,
};

/// Laid-out value texts of the fields, for the pointer observers.
#[derive(SystemParam)]
pub(super) struct ValueTextLayouts<'w, 's> {
    values: Query<
        'w,
        's,
        (
            &'static CupertinoTextFieldValueText,
            &'static TextLayoutInfo,
            &'static ComputedNode,
            &'static UiGlobalTransform,
        ),
    >,
    space: PointerSpace<'w>,
}

impl ValueTextLayouts<'_, '_> {
    /// Layout of the (single) value text owned by `owner`; `None` before
    /// the first layout pass (headless hosts), where callers then only
    /// focus.
    fn layout_of(
        &self,
        owner: Entity,
    ) -> Option<(&TextLayoutInfo, &ComputedNode, &UiGlobalTransform)> {
        self.values
            .iter()
            .find(|(marker, ..)| marker.owner == owner)
            .map(|(_, layout, computed, transform)| (layout, computed, transform))
    }

    /// Resolves the grapheme under a pointer position for `state` via the
    /// shared foundation glyph-hit helper.
    fn hit(
        &self,
        owner: Entity,
        state: &CupertinoTextFieldState,
        pointer_position: Vec2,
    ) -> Option<TextGlyphHit> {
        let (layout, computed, transform) = self.layout_of(owner)?;
        let (main, spans) = value_text_segments(state);
        let mut segment_graphemes = vec![grapheme_count(&main)];
        segment_graphemes.extend(spans.iter().map(|(text, _)| grapheme_count(text)));
        let total_display: usize = segment_graphemes.iter().sum();
        grapheme_hit_at_pointer(
            self.space.to_physical(pointer_position, computed),
            layout,
            computed,
            transform,
            &segment_graphemes,
            total_display,
            state.grapheme_len(),
        )
    }

    /// The pointer position in value-layout coordinates (logical px from
    /// the layout's top-left), for the magnifier gesture stamp
    /// (WP-21-3/CUP-17): the same content point the grapheme hit maps
    /// from, scaled by the value node's inverse scale factor so it shares
    /// the caret-scroll pass's glyph space.
    fn gesture_dp(&self, owner: Entity, pointer_position: Vec2) -> Option<Vec2> {
        let (_, computed, transform) = self.layout_of(owner)?;
        let physical = self.space.to_physical(pointer_position, computed);
        let content = text_layout_pointer_position(physical, computed, transform)?;
        let inverse = positive_or(computed.inverse_scale_factor, 1.0);
        Some(content * inverse)
    }
}

/// Observer: pressing (or double/triple-pressing) the field surface places
/// the caret under the pointer — or selects the word/paragraph there on a
/// double/triple press — instead of only focusing at the end of the text.
/// It closes the desktop menu, like Flutter's `onTapDown`.
pub(super) fn on_text_field_pointer_press(
    press: On<PointerPress>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    mut states: Query<&mut CupertinoTextFieldState>,
    values: ValueTextLayouts,
    handles: Query<&SelectionHandle>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary {
        return;
    }
    // WP-19-1/CUP-18: a press landing on a selection handle belongs
    // to the handle drag that follows, not to caret placement
    // (the press bubbles handle → stack → surface).
    if is_selection_handle(press.original_event_target(), &handles) {
        return;
    }
    let Ok(surface) = surfaces.get(press.entity) else {
        return;
    };
    let owner = surface.owner;
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if state.disabled {
            return;
        }
        values.hit(owner, state, press.pointer.position)
    };
    commands
        .entity(owner)
        .try_remove::<CupertinoDesktopTextSelectionMenuOpen>();
    focus_text_field(owner, &mut states, focus.as_deref_mut());
    let Some(hit) = hit else {
        return;
    };
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if press.count >= 3 {
        // Found-text WP-3/F04: triple press selects the paragraph
        // (the whole value in a single-line field).
        state.select_paragraph_at(hit.grapheme);
    } else if press.count >= 2 {
        state.select_word_at(hit.grapheme);
    } else {
        // WP-6/TXT-12: a soft-wrap boundary hit lands upstream.
        state.set_cursor_with_affinity(hit.grapheme, hit.affinity);
    }
    // WP-19-1/CUP-18: pointer placement is not keyboard-driven, so
    // a resulting live selection may show its handles.
    state.selection_from_keyboard = false;
}

/// Observer: a secondary press selects the word under the pointer and opens
/// the toolbar, like Flutter on macOS and iOS
/// (`widgets/text_selection.dart`, `onSecondaryTap`).
///
/// A selection under the pointer stays if the field has the focus. The menu
/// of a desktop field opens at the pointer. A mobile field shows its bar
/// for the selection.
pub(super) fn on_text_field_secondary_press(
    press: On<PointerPress>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    mut states: Query<&mut CupertinoTextFieldState>,
    values: ValueTextLayouts,
    handles: Query<&SelectionHandle>,
    mut focus: Option<ResMut<InputFocus>>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Secondary
        || is_selection_handle(press.original_event_target(), &handles)
    {
        return;
    }
    let Ok(surface) = surfaces.get(press.entity) else {
        return;
    };
    let owner = surface.owner;
    let (hit, on_selection) = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if state.disabled || !state.can_select() {
            return;
        }
        let hit = values.hit(owner, state, press.pointer.position);
        let on_selection = state.focused
            && state
                .selection_range()
                .zip(hit.as_ref())
                .is_some_and(|((start, end), hit)| (start..=end).contains(&hit.grapheme));
        (hit, on_selection)
    };
    focus_text_field(owner, &mut states, focus.as_deref_mut());
    let Ok(mut state) = states.get_mut(owner) else {
        return;
    };
    if let Some(hit) = hit
        && !on_selection
    {
        state.select_word_at(hit.grapheme);
    }
    state.selection_from_keyboard = false;
    let mut field = commands.entity(owner);
    field.try_remove::<CupertinoTextSelectionToolbarDismissed>();
    if state.selection_form_factor.is_desktop() {
        let position = values.space.to_dp(press.pointer.position);
        field.try_insert(CupertinoDesktopTextSelectionMenuOpen::new(position, &state));
    }
}

/// Observer: dragging with the primary pointer held extends the selection
/// from the press point to the pointer position.
pub(super) fn on_text_field_pointer_drag(
    drag: On<PointerDrag>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    mut states: Query<&mut CupertinoTextFieldState>,
    values: ValueTextLayouts,
    handles: Query<&SelectionHandle>,
    mut magnifiers: Query<&mut CupertinoTextMagnifier>,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    // WP-19-1/CUP-18: handle drags move one endpoint through the
    // handle observer below; the surface extension must not also
    // run for the same gesture.
    if is_selection_handle(drag.original_event_target(), &handles) {
        return;
    }
    let Ok(surface) = surfaces.get(drag.entity) else {
        return;
    };
    let owner = surface.owner;
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if state.disabled {
            return;
        }
        values.hit(owner, state, drag.pointer.position)
    };
    let Some(hit) = hit else {
        return;
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.extend_selection_to_with_affinity(hit.grapheme, hit.affinity);
        // WP-19-1/CUP-18: pointer extension shows handles again.
        state.selection_from_keyboard = false;
    }
    // WP-21-3/CUP-17: the drag also drives the magnifier loupe
    // over the caret (Flutter `updateMagnifier`,
    // `widgets/text_selection.dart:858-908`).
    if let Some(gesture) = values.gesture_dp(owner, drag.pointer.position) {
        note_magnifier_gesture(&mut magnifiers, owner, gesture, None);
    }
}

/// Observer: dragging a selection handle moves only its endpoint
/// (WP-19-1/CUP-18; Flutter's handle pan recognizers,
/// `widgets/text_selection.dart:2138-2158`).
///
/// Propagation stops at the handle so the surface drag observer never
/// also extends the selection for the same gesture. Runs in both
/// pipeline modes: the endpoint write lands on the controller state and
/// the native push phase forwards it into the editor buffer.
pub(super) fn on_text_field_selection_handle_drag(
    mut drag: On<PointerDrag>,
    handles: Query<&CupertinoTextFieldSelectionHandle>,
    mut states: Query<&mut CupertinoTextFieldState>,
    values: ValueTextLayouts,
    mut magnifiers: Query<&mut CupertinoTextMagnifier>,
) {
    drag.propagate(false);
    let Ok(handle) = handles.get(drag.entity) else {
        return;
    };
    let (owner, side) = (handle.owner, handle.side);
    let hit = {
        let Ok(state) = states.get(owner) else {
            return;
        };
        if state.disabled {
            return;
        }
        values.hit(owner, state, drag.pointer.position)
    };
    let Some(hit) = hit else {
        return;
    };
    if let Ok(mut state) = states.get_mut(owner) {
        state.move_selection_endpoint_with_affinity(side, hit.grapheme, hit.affinity);
        // WP-19-1/CUP-18: a handle drag is touch input, so the
        // handles stay visible for the resulting selection.
        state.selection_from_keyboard = false;
    }
    // WP-21-3/CUP-17: a handle drag is the loupe's home gesture
    // (Flutter shows it from the handle pan recognizers,
    // `widgets/text_selection.dart:782,952`); the focal point
    // tracks the dragged endpoint.
    if let Some(gesture) = values.gesture_dp(owner, drag.pointer.position) {
        note_magnifier_gesture(&mut magnifiers, owner, gesture, Some(side));
    }
}

/// Hides the magnifier of the field `entity` belongs to (a surface
/// or a selection handle), shared by the drag-end/cancel observers
/// below (WP-21-3/CUP-17).
fn hide_magnifier_for_entity(
    entity: Entity,
    surfaces: &Query<&CupertinoTextFieldSurface>,
    magnifier_handles: &Query<&CupertinoTextFieldSelectionHandle>,
    magnifiers: &mut Query<&mut CupertinoTextMagnifier>,
) {
    if let Ok(surface) = surfaces.get(entity) {
        hide_magnifier_for_owner(magnifiers, surface.owner);
    } else if let Ok(handle) = magnifier_handles.get(entity) {
        hide_magnifier_for_owner(magnifiers, handle.owner);
    }
}

/// Observer: a primary drag ending over a field surface or one of
/// its selection handles hides the magnifier loupe (Flutter
/// `hideMagnifier` at drag end,
/// `widgets/text_selection.dart:2978,3406`; WP-21-3/CUP-17).
pub(super) fn on_text_field_magnifier_drag_end(
    end: On<PointerDragEnd>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    magnifier_handles: Query<&CupertinoTextFieldSelectionHandle>,
    mut magnifiers: Query<&mut CupertinoTextMagnifier>,
) {
    if end.button != PointerButton::Primary {
        return;
    }
    hide_magnifier_for_entity(end.entity, &surfaces, &magnifier_handles, &mut magnifiers);
}

/// Observer: a cancelled pointer over a field surface or one of
/// its selection handles hides the magnifier loupe (WP-21-3/CUP-17).
pub(super) fn on_text_field_magnifier_cancel(
    cancel: On<PointerCancel>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    magnifier_handles: Query<&CupertinoTextFieldSelectionHandle>,
    mut magnifiers: Query<&mut CupertinoTextMagnifier>,
) {
    hide_magnifier_for_entity(
        cancel.entity,
        &surfaces,
        &magnifier_handles,
        &mut magnifiers,
    );
}

/// The field root a press belongs to: the press entity itself when
/// it is a surface or a native value entity, else the nearest
/// ancestor surface/native mirror (bounded by the shared
/// ancestor-walk budget). `None` for presses outside every field.
fn press_owner(
    entity: Entity,
    surfaces: &Query<&CupertinoTextFieldSurface>,
    natives: &Query<&CupertinoNativeTextInput>,
    parents: &Query<&ChildOf>,
) -> Option<Entity> {
    bevy_ui_foundation::self_and_ancestors(entity, parents).find_map(|current| {
        natives
            .get(current)
            .ok()
            .map(|mirror| mirror.owner)
            .or_else(|| surfaces.get(current).ok().map(|surface| surface.owner))
    })
}

/// Global observer (WP-14/C52): a pointer press outside a focused
/// field's subtree emits [`CupertinoTapOutside`] on that field —
/// Flutter's `onTapOutside` (`editable_text.dart:5723-5727`), which
/// only fires while the field has focus. Notification only: no
/// focus state changes here. A selection toolbar is not outside, as with
/// Flutter's `TextFieldTapRegion`.
///
/// `PointerPress` auto-propagates up the pointer traversal and a
/// global observer runs at every step (with the event target
/// rewritten to the current ancestor), so only the first step —
/// where the current target is still the pressed entity — acts;
/// later steps would otherwise re-emit once per ancestor. The press still
/// reaches the ancestors.
pub(super) fn on_text_field_tap_outside(
    press: On<PointerPress>,
    surfaces: Query<&CupertinoTextFieldSurface>,
    natives: Query<&CupertinoNativeTextInput>,
    parents: Query<&ChildOf>,
    toolbars: Query<(), With<CupertinoTextSelectionToolbarRoot>>,
    states: Query<(Entity, &CupertinoTextFieldState)>,
    mut commands: Commands,
) {
    if press.entity != press.original_event_target()
        || bevy_ui_foundation::self_and_ancestors(press.entity, &parents)
            .any(|entity| toolbars.contains(entity))
    {
        return;
    }
    let owner = press_owner(press.entity, &surfaces, &natives, &parents);
    for (entity, state) in &states {
        if state.focused && Some(entity) != owner {
            commands.trigger(CupertinoTapOutside { entity });
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::*;
    use crate::components::text_inputs::{CupertinoTextField, CupertinoThemeData};
    // The glyph mapping itself now lives in the foundation (WP-6/T14);
    // these assertions pin that the extraction kept it identical.
    use bevy::ui::Node;
    use bevy_ui_foundation::grapheme_index_from_glyphs;

    /// Converts a count to `f32` without the pedantic-denied `as` cast.
    fn count_to_f32(count: usize) -> f32 {
        bevy_ui_foundation::numeric::u32_to_f32(u32::try_from(count).unwrap_or(u32::MAX))
    }
    /// Synthetic single-line glyphs: `count` glyphs in `section`, centres
    /// evenly spread over the normalised line (optionally reversed for RTL).
    fn glyphs(section: u32, count: usize, rtl: bool) -> Vec<(u32, u32, Vec2)> {
        (0..count)
            .map(|index| {
                let along = (count_to_f32(index) + 0.5) / count_to_f32(count);
                let x = if rtl { 1.0 - along } else { along };
                (section, 0, Vec2::new(x, 0.5))
            })
            .collect()
    }

    #[test]
    fn pointer_mapping_counts_glyph_centres_and_scales_per_section() {
        // One section, one glyph per cluster.
        let line = glyphs(0, 11, false);
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.3, 0.5), &line, &[11], 11),
            3,
            "centres left of the pointer bound the caret"
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(-0.5, 0.5), &line, &[11], 11),
            0
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(1.5, 0.5), &line, &[11], 11),
            11
        );

        // Two sections with two glyphs per cluster: proportional inside
        // the second section (2 glyphs into it = 1 grapheme in). Centres
        // are evenly spread over the combined 22-glyph line.
        let mut two: Vec<(u32, u32, Vec2)> = (0..12)
            .map(|index| (0, 0, Vec2::new((count_to_f32(index) + 0.5) / 22.0, 0.5)))
            .collect();
        two.extend((0..10).map(|index| {
            (
                1,
                0,
                Vec2::new((count_to_f32(index + 12) + 0.5) / 22.0, 0.5),
            )
        }));
        let pointer = Vec2::new((14.0_f32) / 22.0, 0.5);
        assert_eq!(grapheme_index_from_glyphs(pointer, &two, &[6, 5], 11), 7);

        // RTL line: visual order reversed, logical index still counts
        // from the logical start (right edge).
        let rtl_line = glyphs(0, 11, true);
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.9, 0.5), &rtl_line, &[11], 11),
            1
        );
        assert_eq!(
            grapheme_index_from_glyphs(Vec2::new(0.01, 0.5), &rtl_line, &[11], 11),
            11
        );
    }

    /// Spawns a text field with a synthetic one-line layout (11 glyphs of
    /// 10 px in a 110x20 box) so pointer placement is deterministic
    /// headless.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive press/drag/double-press scenario"
    )]
    fn pointer_press_places_caret_and_drag_extends_selection() {
        use bevy::app::App;
        use bevy::asset::AssetId;
        use bevy::camera::NormalizedRenderTarget;
        use bevy::math::Rect;
        use bevy::picking::backend::HitData;
        use bevy::picking::pointer::{Location, PointerButton, PointerId};
        use bevy::prelude::MinimalPlugins;
        use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
        use bevy::ui::{ComputedNode, UiGlobalTransform};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let surface = {
            let mut surfaces = app
                .world_mut()
                .query::<(Entity, &CupertinoTextFieldSurface)>();
            surfaces
                .iter(app.world())
                .next()
                .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
        };
        let value = {
            let mut values = app
                .world_mut()
                .query::<(Entity, &CupertinoTextFieldValueText)>();
            values
                .iter(app.world())
                .next()
                .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
        };

        let layout = TextLayoutInfo {
            scale_factor: 1.0,
            glyphs: (0..11)
                .map(|index| PositionedGlyph {
                    position: Vec2::new((count_to_f32(index) + 0.5) * 10.0, 10.0),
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
        };
        let computed = ComputedNode {
            size: Vec2::new(110.0, 20.0),
            content_size: Vec2::new(110.0, 20.0),
            inverse_scale_factor: 1.0,
            ..ComputedNode::default()
        };
        app.world_mut().entity_mut(value).insert((
            layout,
            computed,
            UiGlobalTransform::from_translation(Vec2::new(55.0, 10.0)),
        ));

        let pointer = |position: Vec2| {
            bevy::picking::events::Pointer::new(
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
        let hit = HitData::new(value, 0.0, None, None);
        // Press at x=65: six glyph centres (5..55) are left of it.
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            hit: hit.clone(),
            count: 1,
        });
        app.update();
        let state = app.world().get::<CupertinoTextFieldState>(root).unwrap();
        assert!(state.focused, "press focuses the field");
        assert_eq!(state.cursor, 6, "press places the caret under the pointer");
        assert_eq!(
            state.caret_affinity(),
            bevy_ui_foundation::TextAffinity::Downstream,
            "a mid-line hit is downstream (WP-6/TXT-12)"
        );

        // Drag to x=25: two centres left of it; selection spans anchor 6.
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer(Vec2::new(25.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(-40.0, 0.0),
            delta: Vec2::new(-40.0, 0.0),
        });
        app.update();
        let state = app.world().get::<CupertinoTextFieldState>(root).unwrap();
        assert_eq!(state.selection_range(), Some((2, 6)));

        // Double press at x=95 selects the word there ("world").
        app.world_mut().trigger(PointerPress {
            entity: surface,
            pointer: pointer(Vec2::new(95.0, 10.0)),
            button: PointerButton::Primary,
            hit,
            count: 2,
        });
        app.update();
        let state = app.world().get::<CupertinoTextFieldState>(root).unwrap();
        assert_eq!(state.selection_range(), Some((6, 11)));
        assert_eq!(state.selected_text(), "world");
    }
}

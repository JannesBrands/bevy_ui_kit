//! Cupertino text magnifier loupe for text and search fields
//! (WP-21-3/CUP-17).
//!
//! Flutter shows a loupe while the user drags a selection (touch
//! drag, long-press drag, or a selection-handle drag) on Android
//! and iOS (`cupertino/text_field.dart:1049-1067,1594-1595`,
//! `widgets/text_selection.dart:2807,3170,3229`): the
//! `CupertinoTextMagnifier` (`cupertino/magnifier.dart:34-48`) follows
//! the gesture horizontally, resists downward movement by
//! `dragResistance`, hides once the gesture passes
//! `hideBelowThreshold` below the caret line, and animates in/out
//! over 150 ms while gliding to each new position over 45 ms. The
//! loupe itself is 80×47.5 with an elliptical 60×50 corner radius, a
//! 2 dp primary-colour border, and a focal point below its centre
//! (`kMagnifierAboveFocalPoint = -26`, `magnifier.dart:249-263,304-317`).
//!
//! Bevy has no framebuffer-sampling loupe primitive, so — like the
//! selection handles (WP-19-1/CUP-18) — the loupe is composed from
//! plain `bevy_ui` nodes in the field's stack
//! (`super::text_field_stack`, next to the caret and handles): an
//! elliptical, clipped loupe node whose child is a clone of the
//! value text positioned so the caret point sits under the loupe's
//! focal point at 1:1 (Flutter's default `magnificationScale` is
//! also 1.0, `magnifier.dart:262,341-342`). The clone paints the
//! field's display text (bullets on secure fields), so a secure
//! secret never reaches the loupe. Positioning, visibility, and
//! the 45/150 ms animations are owned by the caret-scroll pass
//! (`super::text_field_scroll::sync_text_field_caret_scroll_system`);
//! the pointer observers stamp the live gesture onto this component
//! (`note_magnifier_gesture`) and clear it on drag end/cancel
//! (`hide_magnifier_for_owner`), mirroring Flutter's
//! `showMagnifier`/`updateMagnifier`/`hideMagnifier` calls.
//!
//! Platform gating: Flutter's built-in configuration shows the
//! loupe only on Android/iOS and shows nothing on desktop
//! (`text_field.dart:1049-1067,1453-1471`). This crate has no platform
//! resource to read (the foundation deliberately never auto-detects
//! the OS), so the loupe defaults on — the touch-drag path it
//! models — and desktop hosts gate it off either with
//! [`CupertinoTextField::magnifier_enabled`] `false` (Flutter's
//! `TextMagnifierConfiguration.disabled()`) or, since WP-23-11/
//! CUP-08, by selecting the desktop form factor, which the caret
//! scroll pass folds into
//! [`CupertinoTextFieldState::magnifier_effectively_enabled`].

use super::{
    BackgroundColor, BorderRadius, ChildOf, Color, Commands, Component, CupertinoColors,
    CupertinoSearchTextField, CupertinoTextField, CupertinoThemeData, Display, EasingCurve, Entity,
    Justify, Node, Pickable, PositionType, Query, TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP,
    TEXT_MAGNIFIER_BORDER_WIDTH_DP, TEXT_MAGNIFIER_DRAG_ANIMATION_SECS,
    TEXT_MAGNIFIER_DRAG_RESISTANCE, TEXT_MAGNIFIER_ELLIPSE_RADIUS_X_DP,
    TEXT_MAGNIFIER_ELLIPSE_RADIUS_Y_DP, TEXT_MAGNIFIER_HEIGHT_DP,
    TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP, TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP,
    TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS, TEXT_MAGNIFIER_WIDTH_DP, TextColor, TextLayout,
    TimedCurve, UiOpacity, UiTransform, Val, spawn_text_node,
};
use bevy::math::Vec2;
use bevy::ui::{CornerRadius, Outline, Overflow};
use bevy_ui_foundation::SelectionHandleSide;

/// Returns `value` when finite, else `fallback`.
const fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// Whether the magnifier hides for a gesture position.
///
/// Flutter `magnifier.dart:149-156`: hide when
/// `center − gesture < −hideBelowThreshold`, i.e. the gesture is
/// more than the threshold below the line centre. A non-finite
/// threshold reads as [`TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP`];
/// non-finite positions hide (there is nothing sane to draw).
#[must_use]
pub fn cupertino_magnifier_should_hide(
    gesture_y_dp: f32,
    caret_center_y_dp: f32,
    hide_below_threshold_dp: f32,
) -> bool {
    if !gesture_y_dp.is_finite() || !caret_center_y_dp.is_finite() {
        return true;
    }
    let threshold = if hide_below_threshold_dp.is_finite() && hide_below_threshold_dp >= 0.0 {
        hide_below_threshold_dp
    } else {
        TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP
    };
    caret_center_y_dp - gesture_y_dp < -threshold
}

/// The loupe lens centre Y for a gesture position.
///
/// Flutter `magnifier.dart:165-170`: never above the line centre,
/// and below it by only `1 / dragResistance` of the gesture's
/// excess. A non-positive or non-finite resistance reads as
/// [`TEXT_MAGNIFIER_DRAG_RESISTANCE`].
#[must_use]
pub fn cupertino_magnifier_lens_center_y(
    caret_center_y_dp: f32,
    gesture_y_dp: f32,
    drag_resistance: f32,
) -> f32 {
    let center = finite_or(caret_center_y_dp, 0.0);
    let gesture = finite_or(gesture_y_dp, center);
    let resistance = if drag_resistance.is_finite() && drag_resistance > 0.0 {
        drag_resistance
    } else {
        TEXT_MAGNIFIER_DRAG_RESISTANCE
    };
    let resisted = center - (center - gesture) / resistance;
    finite_or(center.max(resisted), center)
}

/// Vertical focal-point adjustment for a gesture position.
///
/// Flutter `_verticalFocalPointAdjustment = center − lensY`
/// (`magnifier.dart:200`): zero while the gesture is at or above
/// the line centre, increasingly negative as the lens resists
/// downward.
#[must_use]
pub fn cupertino_magnifier_focal_adjustment_y(caret_center_y_dp: f32, gesture_y_dp: f32) -> f32 {
    let center = finite_or(caret_center_y_dp, 0.0);
    center - cupertino_magnifier_lens_center_y(center, gesture_y_dp, TEXT_MAGNIFIER_DRAG_RESISTANCE)
}

/// The loupe's top-left position in stack coordinates.
///
/// Flutter `magnifier.dart:165-195`: the raw position centres the
/// 80 dp loupe on the gesture x and places it
/// `height − kMagnifierAboveFocalPoint` above the lens centre,
/// then shifts horizontally so no part of the loupe crosses the
/// [`TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP`] inset of a field
/// `bounds_width_dp` wide. A non-positive or non-finite bounds
/// width (pre-layout hosts) skips the horizontal clamp; a bounds
/// width too narrow for the loupe plus insets clamps to the inset.
#[must_use]
pub fn cupertino_magnifier_position(
    gesture_dp: Vec2,
    caret_center_y_dp: f32,
    bounds_width_dp: f32,
) -> Vec2 {
    let lens_y = cupertino_magnifier_lens_center_y(
        caret_center_y_dp,
        gesture_dp.y,
        TEXT_MAGNIFIER_DRAG_RESISTANCE,
    );
    let raw_x = TEXT_MAGNIFIER_WIDTH_DP
        .mul_add(-0.5, finite_or(gesture_dp.x, TEXT_MAGNIFIER_WIDTH_DP * 0.5));
    let raw_y = lens_y - (TEXT_MAGNIFIER_HEIGHT_DP - TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP);
    let x = if bounds_width_dp.is_finite() && bounds_width_dp > 0.0 {
        let lo = TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP;
        let hi = (bounds_width_dp - lo - TEXT_MAGNIFIER_WIDTH_DP).max(lo);
        finite_or(raw_x, lo).clamp(lo, hi)
    } else {
        finite_or(raw_x, 0.0)
    };
    Vec2::new(x, finite_or(raw_y, 0.0))
}

/// The loupe focal point in loupe-local coordinates.
///
/// Flutter `magnifier.dart:346-348`: the base focal point
/// `(width/2, height/2 − kMagnifierAboveFocalPoint)` with its Y
/// scaled by the in/out value, plus the vertical adjustment.
/// `in_out` clamps to `0..=1`; non-finite reads as `0`.
#[must_use]
pub fn cupertino_magnifier_focal_point(in_out: f32, focal_adjustment_y_dp: f32) -> Vec2 {
    let progress = if in_out.is_finite() {
        in_out.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let base_y = TEXT_MAGNIFIER_HEIGHT_DP.mul_add(0.5, -TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP);
    Vec2::new(
        TEXT_MAGNIFIER_WIDTH_DP * 0.5,
        base_y.mul_add(progress, finite_or(focal_adjustment_y_dp, 0.0)),
    )
}

/// The loupe's entrance translation Y at in/out progress `in_out`.
///
/// Flutter `magnifier.dart:350-355`: `Offset.lerp(Offset(0,
/// −kMagnifierAboveFocalPoint), zero, value)` — the loupe starts
/// 26 dp low and rises into place as it fades in.
#[must_use]
pub fn cupertino_magnifier_in_out_translation_y(in_out: f32) -> f32 {
    let progress = if in_out.is_finite() {
        in_out.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (-TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP).mul_add(1.0 - progress, 0.0)
}

/// Loupe root of a text or search field (WP-21-3/CUP-17).
///
/// Carries the live drag gesture (in value-layout coordinates,
/// logical px) the pointer observers stamp, the endpoint the
/// loupe's focal point tracks, and the 45 ms drag-position /
/// 150 ms in-out animation curves the caret-scroll pass steps.
/// The pass shows the loupe only while a drag is live
/// (its `dragging` flag), the field is enabled and focused, the
/// gesture has not passed the hide-below threshold, and glyph
/// layout backed the focal endpoint.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct CupertinoTextMagnifier {
    /// Owning text field root.
    pub owner: Entity,
    /// Live gesture position in value-layout coordinates (logical
    /// px from the layout's top-left), stamped by the pointer
    /// observers on every drag event.
    pub(super) gesture_layout_dp: Option<Vec2>,
    /// Whether a pointer drag is currently driving the loupe
    /// (cleared on drag end/cancel, as Flutter hides the magnifier
    /// at drag end, `widgets/text_selection.dart:2978`).
    pub(super) dragging: bool,
    /// Selection endpoint the focal point tracks (`None` = the
    /// caret, the surface-drag case; `Some(side)` = the handle
    /// being dragged).
    pub(super) focus_side: Option<SelectionHandleSide>,
    /// Whether the loupe's show target was active at the last
    /// paint pass (the hidden→shown edge snaps the drag curves to
    /// the target so the loupe never flies in from the origin).
    pub(super) shown: bool,
    /// Show/hide progress over
    /// [`TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS`] (`easeOut`).
    pub(super) in_out: TimedCurve,
    /// Loupe left over [`TEXT_MAGNIFIER_DRAG_ANIMATION_SECS`].
    pub(super) position_x: TimedCurve,
    /// Loupe top over [`TEXT_MAGNIFIER_DRAG_ANIMATION_SECS`].
    pub(super) position_y: TimedCurve,
}

/// Cloned value text inside a [`CupertinoTextMagnifier`] loupe.
///
/// The caret-scroll pass keeps its content, font, colour, and
/// offset in step with the owning field's value so the gesture
/// point reads under the loupe's focal point.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoTextMagnifierContent {
    /// Owning text field root.
    pub owner: Entity,
}

/// Stamps a live drag gesture onto `owner`'s magnifier
/// (`showMagnifier` on the first drag event,
/// `updateMagnifier` on the rest,
/// `widgets/text_selection.dart:1188-1215,1917-1924`).
///
/// `focus_side` names the endpoint the focal point tracks: the
/// dragged handle's side, or `None` for a surface drag (the caret).
pub(super) fn note_magnifier_gesture(
    magnifiers: &mut Query<&mut CupertinoTextMagnifier>,
    owner: Entity,
    gesture_layout_dp: Vec2,
    focus_side: Option<SelectionHandleSide>,
) {
    for mut magnifier in magnifiers.iter_mut() {
        if magnifier.owner == owner
            && gesture_layout_dp.x.is_finite()
            && gesture_layout_dp.y.is_finite()
        {
            magnifier.gesture_layout_dp = Some(gesture_layout_dp);
            magnifier.focus_side = focus_side;
            magnifier.dragging = true;
        }
    }
}

/// Hides `owner`'s magnifier at drag end/cancel (Flutter
/// `hideMagnifier` at the end of handle and text drags,
/// `widgets/text_selection.dart:1063,1071,2978,3406`); the
/// caret-scroll pass fades the loupe out over the in/out duration.
pub(super) fn hide_magnifier_for_owner(
    magnifiers: &mut Query<&mut CupertinoTextMagnifier>,
    owner: Entity,
) {
    for mut magnifier in magnifiers.iter_mut() {
        if magnifier.owner == owner {
            magnifier.dragging = false;
        }
    }
}

/// Spawns the magnifier loupe under `stack` for `owner` and returns
/// its root entity.
///
/// The root starts hidden (`Display::None`, opacity 0) sized
/// 80×47.5 with the elliptical 60×50 corner radius and a 2 dp
/// primary-colour outline; its child is the cloned value text the
/// caret-scroll pass aligns under the focal point. The initial
/// clone width is the loupe width; the pass re-derives it from the
/// laid-out value width every frame.
pub(super) fn spawn_text_magnifier(
    commands: &mut Commands,
    stack: Entity,
    owner: Entity,
    theme: &CupertinoThemeData,
    state: &super::CupertinoTextFieldState,
    font_size_dp: f32,
    justify: Justify,
) -> Entity {
    let loupe = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(TEXT_MAGNIFIER_WIDTH_DP),
                height: Val::Px(TEXT_MAGNIFIER_HEIGHT_DP),
                flex_shrink: 0.0,
                display: Display::None,
                overflow: Overflow::clip(),
                border_radius: BorderRadius::all(CornerRadius {
                    x: Val::Px(TEXT_MAGNIFIER_ELLIPSE_RADIUS_X_DP),
                    y: Val::Px(TEXT_MAGNIFIER_ELLIPSE_RADIUS_Y_DP),
                }),
                ..Node::default()
            },
            BackgroundColor(Color::NONE),
            Outline {
                width: Val::Px(TEXT_MAGNIFIER_BORDER_WIDTH_DP),
                offset: Val::Px(0.0),
                color: theme.resolved_primary_color(),
            },
            UiOpacity(0.0),
            UiTransform::default(),
            CupertinoTextMagnifier {
                owner,
                gesture_layout_dp: None,
                dragging: false,
                focus_side: None,
                shown: false,
                in_out: TimedCurve::new(
                    0.0,
                    0.0,
                    TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS,
                    EasingCurve::EaseOut,
                ),
                position_x: TimedCurve::new(
                    0.0,
                    0.0,
                    TEXT_MAGNIFIER_DRAG_ANIMATION_SECS,
                    EasingCurve::EaseOut,
                ),
                position_y: TimedCurve::new(
                    0.0,
                    0.0,
                    TEXT_MAGNIFIER_DRAG_ANIMATION_SECS,
                    EasingCurve::EaseOut,
                ),
            },
            Pickable::IGNORE,
            ChildOf(stack),
        ))
        .id();
    let content = spawn_text_node(
        commands,
        loupe,
        state.display_text(),
        &theme.text_theme.text,
        font_size_dp,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            top: Val::Px(0.0),
            width: Val::Px(TEXT_MAGNIFIER_WIDTH_DP),
            flex_shrink: 0.0,
            ..Node::default()
        },
    );
    commands.entity(content).insert((
        CupertinoTextMagnifierContent { owner },
        TextColor(theme.resolved_color(&CupertinoColors::LABEL)),
        TextLayout::justify(justify),
    ));
    loupe
}

impl CupertinoTextField {
    /// Sets whether the text magnifier loupe follows pointer drags
    /// (Flutter `magnifierConfiguration`, default on for
    /// `CupertinoTextField` on iOS/Android; `false` mirrors
    /// `TextMagnifierConfiguration.disabled()`,
    /// `cupertino/text_field.dart:828-842,1594-1595`; WP-21-3/CUP-17).
    #[must_use]
    pub const fn magnifier_enabled(mut self, enabled: bool) -> Self {
        self.state.magnifier_enabled = enabled;
        self
    }
}

impl CupertinoSearchTextField {
    /// Sets whether the text magnifier loupe follows pointer drags
    /// (Flutter `magnifierConfiguration`, default on; `false`
    /// mirrors `TextMagnifierConfiguration.disabled()`,
    /// `cupertino/text_field.dart:1594-1595`; WP-21-3/CUP-17). The
    /// search field delegates to `CupertinoTextField`
    /// (`cupertino/search_field.dart:565-578`), so it carries the
    /// same loupe.
    #[must_use]
    pub const fn magnifier_enabled(mut self, enabled: bool) -> Self {
        self.state.magnifier_enabled = enabled;
        self
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "assertions on just-spawned fixture entities"
)]
mod tests {
    use super::super::{
        CupertinoTextField, CupertinoTextFieldState, CupertinoTextFieldSurface,
        CupertinoTextFieldValueText, CupertinoThemeData,
    };
    use super::*;
    use bevy::app::App;
    use bevy::asset::AssetId;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::ecs::hierarchy::Children;
    use bevy::math::Rect;
    use bevy::picking::events::{Pointer, PointerDrag, PointerDragEnd};
    use bevy::picking::pointer::{Location, PointerButton, PointerId};
    use bevy::prelude::MinimalPlugins;
    use bevy::text::{GlyphAtlasInfo, PositionedGlyph, TextLayoutInfo};
    use bevy::time::{Time, TimeUpdateStrategy, Virtual};
    use bevy::ui::{ComputedNode, UiGlobalTransform, Val2};
    use std::time::Duration;

    /// Closeness assert for the non-binary-exact Flutter decimals.
    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.0001,
            "{actual} should be within tolerance of {expected}"
        );
    }

    // CUP-17 geometry (Flutter `cupertino/magnifier.dart:44-46,249,
    // 304-317`): 80x47.5 loupe, elliptical 60x50 radius, resistance
    // 10, hide-below 48, edge padding 10, above-focal -26, 45/150 ms.
    #[test]
    fn magnifier_constants_match_flutter_defaults() {
        assert_close(TEXT_MAGNIFIER_WIDTH_DP, 80.0);
        assert_close(TEXT_MAGNIFIER_HEIGHT_DP, 47.5);
        assert_close(TEXT_MAGNIFIER_ELLIPSE_RADIUS_X_DP, 60.0);
        assert_close(TEXT_MAGNIFIER_ELLIPSE_RADIUS_Y_DP, 50.0);
        assert_close(TEXT_MAGNIFIER_DRAG_RESISTANCE, 10.0);
        assert_close(TEXT_MAGNIFIER_HIDE_BELOW_THRESHOLD_DP, 48.0);
        assert_close(TEXT_MAGNIFIER_HORIZONTAL_EDGE_PADDING_DP, 10.0);
        assert_close(TEXT_MAGNIFIER_ABOVE_FOCAL_POINT_DP, -26.0);
        assert_close(TEXT_MAGNIFIER_BORDER_WIDTH_DP, 2.0);
        assert_close(TEXT_MAGNIFIER_DRAG_ANIMATION_SECS, 0.045);
        assert_close(TEXT_MAGNIFIER_IN_OUT_ANIMATION_SECS, 0.150);
    }

    #[test]
    fn magnifier_hides_more_than_48_below_the_line_centre() {
        // Line centre at y=100 (Flutter `magnifier.dart:149-156`).
        assert!(!cupertino_magnifier_should_hide(100.0, 100.0, 48.0));
        assert!(!cupertino_magnifier_should_hide(52.0, 100.0, 48.0));
        assert!(!cupertino_magnifier_should_hide(148.0, 100.0, 48.0));
        assert!(cupertino_magnifier_should_hide(148.1, 100.0, 48.0));
        assert!(cupertino_magnifier_should_hide(200.0, 100.0, 48.0));
        // A NaN threshold reads as the 48 default.
        assert!(cupertino_magnifier_should_hide(200.0, 100.0, f32::NAN));
        assert!(!cupertino_magnifier_should_hide(120.0, 100.0, f32::NAN));
    }

    #[test]
    fn magnifier_lens_resists_downward_drag_by_ten() {
        // Gesture on the line: lens on the centre (never above it).
        assert_eq!(cupertino_magnifier_lens_center_y(100.0, 100.0, 10.0), 100.0);
        assert_eq!(cupertino_magnifier_lens_center_y(100.0, 40.0, 10.0), 100.0);
        // 60 below the centre: lens moves only 6 down.
        assert_eq!(cupertino_magnifier_lens_center_y(100.0, 160.0, 10.0), 106.0);
        assert_eq!(cupertino_magnifier_focal_adjustment_y(100.0, 160.0), -6.0);
        assert_eq!(cupertino_magnifier_focal_adjustment_y(100.0, 40.0), 0.0);
        // Invalid resistance falls back to 10.
        assert_eq!(cupertino_magnifier_lens_center_y(100.0, 160.0, 0.0), 106.0);
        assert_eq!(
            cupertino_magnifier_lens_center_y(100.0, 160.0, f32::NAN),
            106.0
        );
    }

    #[test]
    fn magnifier_position_centres_on_gesture_and_clamps_to_edges() {
        // Gesture (200, 100) on the line centre, bounds 400 wide:
        // x = 200 - 40 = 160, y = 100 - (47.5 + 26) = 26.5.
        assert_eq!(
            cupertino_magnifier_position(Vec2::new(200.0, 100.0), 100.0, 400.0),
            Vec2::new(160.0, 26.5)
        );
        // Near the left edge the loupe shifts right to the 10 inset.
        assert_eq!(
            cupertino_magnifier_position(Vec2::new(5.0, 100.0), 100.0, 400.0).x,
            10.0
        );
        // Near the right edge it shifts left: 400 - 10 - 80 = 310.
        assert_eq!(
            cupertino_magnifier_position(Vec2::new(395.0, 100.0), 100.0, 400.0).x,
            310.0
        );
        // Gesture 60 below the centre: lens at +6, top follows.
        assert_eq!(
            cupertino_magnifier_position(Vec2::new(200.0, 160.0), 100.0, 400.0),
            Vec2::new(160.0, 32.5)
        );
        // No bounds (pre-layout): no horizontal clamp.
        assert_eq!(
            cupertino_magnifier_position(Vec2::new(5.0, 100.0), 100.0, 0.0).x,
            -35.0
        );
    }

    #[test]
    fn magnifier_focal_point_and_entrance_translation_follow_flutter() {
        // Settled: (40, 47.5/2 + 26) = (40, 49.75), no translation.
        assert_eq!(
            cupertino_magnifier_focal_point(1.0, 0.0),
            Vec2::new(40.0, 49.75)
        );
        assert_eq!(cupertino_magnifier_in_out_translation_y(1.0), 0.0);
        // Halfway in: focal Y halves, translation is 13 down.
        assert_eq!(
            cupertino_magnifier_focal_point(0.5, 0.0),
            Vec2::new(40.0, 24.875)
        );
        assert_eq!(cupertino_magnifier_in_out_translation_y(0.5), 13.0);
        // Closed: full 26 down, focal Y at the adjustment only.
        assert_eq!(cupertino_magnifier_in_out_translation_y(0.0), 26.0);
        assert_eq!(
            cupertino_magnifier_focal_point(0.0, -6.0),
            Vec2::new(40.0, -6.0)
        );
    }

    fn magnifier_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_plugins(crate::foundations::CupertinoFoundationsPlugin);
        app.add_plugins(crate::components::text_inputs::CupertinoTextInputsPlugin);
        // Frozen zero clock (the shared test-harness pattern): the
        // 45/150 ms loupe curves step only when a test installs a
        // manual duration, so settling is exact.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.world_mut()
            .resource_mut::<Time<Virtual>>()
            .set_max_delta(Duration::from_secs(60));
        app.update();
        app
    }

    /// Steps the frozen clock by `millis` and runs one update.
    fn step_ms(app: &mut App, millis: u64) {
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            millis,
        )));
        app.update();
    }

    fn find_one<T: Component>(app: &mut App) -> Entity {
        let mut query = app.world_mut().query::<(Entity, &T)>();
        query
            .iter(app.world())
            .next()
            .map_or(Entity::PLACEHOLDER, |(entity, _)| entity)
    }

    /// 11 glyph centres 10 px apart on one 20 dp line.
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

    fn pointer_at(position: Vec2) -> Pointer {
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

    /// Spawns a focused-ready field with the synthetic layout and
    /// returns `(app, root, surface, loupe)`.
    fn magnifier_fixture() -> (App, Entity, Entity, Entity) {
        let mut app = magnifier_app();
        let theme = app.world().resource::<CupertinoThemeData>().clone();
        let root = {
            let mut commands = app.world_mut().commands();
            let parent = commands.spawn(Node::default()).id();
            CupertinoTextField::new()
                .value("hello world")
                .spawn(&mut commands, parent, &theme)
        };
        app.world_mut().flush();
        let value = find_one::<CupertinoTextFieldValueText>(&mut app);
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
        let surface = find_one::<CupertinoTextFieldSurface>(&mut app);
        let loupe = find_one::<CupertinoTextMagnifier>(&mut app);
        (app, root, surface, loupe)
    }

    /// CUP-17: the loupe spawns hidden at 80x47.5 with the
    /// elliptical radius and primary outline, then a surface drag
    /// shows it settled on the gesture (150 ms in/out, 45 ms glide
    /// snapped on show), and drag end fades it back out.
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "single cohesive spawn/drag/show/hide scenario"
    )]
    fn magnifier_shows_on_drag_and_hides_on_drag_end() {
        let (mut app, root, surface, loupe) = magnifier_fixture();
        assert_ne!(loupe, Entity::PLACEHOLDER, "loupe spawns in the stack");
        let node = app.world().get::<Node>(loupe).unwrap().clone();
        assert_eq!(node.width, Val::Px(80.0));
        assert_eq!(node.height, Val::Px(47.5));
        assert_eq!(node.display, Display::None);
        assert_eq!(
            node.border_radius.top_left,
            CornerRadius {
                x: Val::Px(60.0),
                y: Val::Px(50.0)
            }
        );
        let outline = app.world().get::<Outline>(loupe).unwrap();
        assert_eq!(outline.width, Val::Px(2.0));
        assert_eq!(
            outline.color,
            app.world()
                .resource::<CupertinoThemeData>()
                .resolved_primary_color()
        );
        // One clone child carrying the display text.
        let children = app.world().get::<Children>(loupe).unwrap();
        assert_eq!(children.len(), 1);
        let content = *children.iter().next().unwrap();
        assert!(
            app.world()
                .get::<CupertinoTextMagnifierContent>(content)
                .is_some()
        );

        // Focus + drag at window (65, 10): layout gesture (65, 10),
        // stack gesture (72, 17) = the line centre height.
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(10.0, 0.0),
            delta: Vec2::new(10.0, 0.0),
        });
        app.world_mut().flush();
        let magnifier = app.world().get::<CupertinoTextMagnifier>(loupe).unwrap();
        assert!(magnifier.dragging, "the drag stamps the gesture");
        app.update();
        let magnifier = app.world().get::<CupertinoTextMagnifier>(loupe).unwrap();
        assert_eq!(magnifier.in_out.to, 1.0, "show target is on");

        // Settle the 150 ms in/out: opacity 1, display Flex, loupe
        // at gesture stack (72, 17) -> top-left (32, -56.5).
        step_ms(&mut app, 200);
        let node = app.world().get::<Node>(loupe).unwrap().clone();
        assert_eq!(node.display, Display::Flex);
        assert_eq!(node.left, Val::Px(32.0));
        assert_eq!(node.top, Val::Px(-56.5));
        assert_eq!(app.world().get::<UiOpacity>(loupe).unwrap().0, 1.0);
        assert_eq!(
            app.world().get::<UiTransform>(loupe).unwrap().translation,
            Val2::px(0.0, 0.0)
        );
        // Clone offset: padding 7 - focal (40, 49.75) - loupe origin.
        let content_node = app.world().get::<Node>(content).unwrap().clone();
        assert_eq!(content_node.left, Val::Px(-65.0));
        assert_eq!(content_node.top, Val::Px(13.75));
        assert_eq!(content_node.width, Val::Px(110.0));

        // Drag end hides it again after the fade.
        app.world_mut().trigger(PointerDragEnd {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(10.0, 0.0),
        });
        app.world_mut().flush();
        step_ms(&mut app, 200);
        assert_eq!(
            app.world().get::<Node>(loupe).unwrap().display,
            Display::None
        );
        assert_eq!(app.world().get::<UiOpacity>(loupe).unwrap().0, 0.0);
    }

    /// CUP-17: a gesture more than 48 dp below the line centre
    /// hides the loupe even mid-drag, and disabling the magnifier
    /// never shows it.
    #[test]
    fn magnifier_hides_below_threshold_and_when_disabled() {
        let (mut app, root, surface, loupe) = magnifier_fixture();
        app.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root, bevy::input_focus::FocusCause::Navigated);
        // Window y=80 -> layout y=80 -> stack y=87: 70 below the
        // line centre (stack 17), past the 48 threshold.
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 80.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, 70.0),
            delta: Vec2::new(0.0, 70.0),
        });
        app.world_mut().flush();
        step_ms(&mut app, 200);
        assert_eq!(
            app.world().get::<Node>(loupe).unwrap().display,
            Display::None,
            "below-threshold gesture keeps the loupe hidden"
        );
        assert_eq!(
            app.world()
                .get::<CupertinoTextMagnifier>(loupe)
                .unwrap()
                .in_out
                .to,
            0.0
        );

        // Back above the line: the same drag shows it again.
        app.world_mut().trigger(PointerDrag {
            entity: surface,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(0.0, -70.0),
            delta: Vec2::new(0.0, -70.0),
        });
        app.world_mut().flush();
        step_ms(&mut app, 200);
        assert_eq!(
            app.world().get::<Node>(loupe).unwrap().display,
            Display::Flex,
            "returning above the threshold re-shows the loupe"
        );

        // Disabled magnifier: the builder opt-out wins over drags.
        let (mut app2, root2, surface2, loupe2) = {
            let mut app = magnifier_app();
            let theme = app.world().resource::<CupertinoThemeData>().clone();
            let root = {
                let mut commands = app.world_mut().commands();
                let parent = commands.spawn(Node::default()).id();
                CupertinoTextField::new()
                    .value("hello world")
                    .magnifier_enabled(false)
                    .spawn(&mut commands, parent, &theme)
            };
            app.world_mut().flush();
            let value = find_one::<CupertinoTextFieldValueText>(&mut app);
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
            let surface = find_one::<CupertinoTextFieldSurface>(&mut app);
            let loupe = find_one::<CupertinoTextMagnifier>(&mut app);
            (app, root, surface, loupe)
        };
        app2.world_mut()
            .resource_mut::<bevy::input_focus::InputFocus>()
            .set(root2, bevy::input_focus::FocusCause::Navigated);
        app2.world_mut().trigger(PointerDrag {
            entity: surface2,
            pointer: pointer_at(Vec2::new(65.0, 10.0)),
            button: PointerButton::Primary,
            distance: Vec2::new(10.0, 0.0),
            delta: Vec2::new(10.0, 0.0),
        });
        app2.world_mut().flush();
        step_ms(&mut app2, 200);
        assert_eq!(
            app2.world().get::<Node>(loupe2).unwrap().display,
            Display::None,
            "magnifier_enabled(false) never shows the loupe"
        );
        let state = app2.world().get::<CupertinoTextFieldState>(root2).unwrap();
        assert!(!state.magnifier_enabled);
    }
}

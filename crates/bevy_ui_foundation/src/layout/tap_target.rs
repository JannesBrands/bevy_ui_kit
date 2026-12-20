//! Tap-target footprint layout: an outer, pickable hit node that centres
//! the painted surface inside a minimum interactive dimension.
//!
//! Flutter resolves `minimumSize` on the painted `Material`, then wraps it
//! in `_InputPadding` (`button_style_button.dart` › `_InputPadding`,
//! `kMinInteractiveDimension` = 48 dp): the layout box grows to the tap
//! target while the painted surface stays centred, and taps in the padding
//! zone are redirected onto the child (`_RenderInputPadding::hitTest`).
//!
//! Bevy picking, by contrast, hit-tests only a node's border box
//! (`ComputedNode` rect); `Node::margin` is layout space *outside* that
//! rect, so reserving the shortfall as margin (the old action-node trick)
//! leaves the 4 dp strips around a 40 dp surface as dead click area.
//! An outer node floored at the footprint is inside its own border box,
//! so the outer node is the hit rect: the painted surface becomes its
//! centred, non-pickable child and the whole footprint answers pointer
//! input. Centring (not a padding inset baked from the painted
//! *minimum*) mirrors `_RenderInputPadding` exactly: its size is
//! `max(childSize, minSize)` with the child offset by
//! `Alignment.center.alongOffset(size - childSize)`
//! (`button_style_button.dart:695-725`), so when the painted content
//! grows past its minimum — an explicit small `minimum_width_dp`, a
//! long label, a larger text scale — the footprint grows around the
//! actual painted surface instead of inflating by a stale inset
//! derived from the minimum (re-audit B01). This is the same
//! outer-`Button`/inner-surface composition the Md3 segmented buttons and
//! chips already used; these helpers lift it into the design-system
//! agnostic foundation so Cupertino can compose the identical structure
//! without depending on `bevy_ui_material`.

use bevy::ui::{AlignItems, FlexDirection, JustifyContent, Node, UiRect, Val};

/// Sanitises a footprint extent: non-finite or negative values mean "no
/// footprint constraint" and collapse to `0`.
#[must_use]
const fn sanitise_extent(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Returns the symmetric per-side inset that centres a painted surface of
/// at least `painted_min_dp` inside a layout footprint of
/// `footprint_dp`: half the shortfall, clamped at `0`.
///
/// `footprint_inset(48.0, 40.0)` is `4.0` (Flutter's padded 40 dp surface
/// inside the 48 dp `_InputPadding` target,
/// `button_style_button.dart:578-589`); a shrink-wrap footprint (`0`) or a
/// painted surface at least as large as the footprint yields `0`. Invalid
/// inputs are sanitised per axis instead of poisoning the layout: a
/// non-finite or negative footprint collapses to `0` (no inset), a
/// non-finite or negative painted extent collapses to a `0` dp surface
/// (inset = half the footprint).
#[must_use]
pub const fn footprint_inset(footprint_dp: f32, painted_min_dp: f32) -> f32 {
    let footprint = sanitise_extent(footprint_dp);
    let painted = sanitise_extent(painted_min_dp);
    if footprint <= painted {
        0.0
    } else {
        (footprint - painted) * 0.5
    }
}

/// Builds the outer tap-target node: a centred row whose minimum extents
/// are `max(footprint, painted_min)` per axis, with zero padding.
///
/// The node's border box — the rect Bevy picking hit-tests — spans at
/// least the full footprint, and `align_items`/`justify_content`
/// [`AlignItems::Center`]/[`JustifyContent::Center`] centre the painted
/// child inside it, exactly like `_RenderInputPadding` centres its child
/// (`button_style_button.dart:718-725`). At the painted minimum the
/// resulting per-side offset is [`footprint_inset`]; when the painted
/// content grows past that minimum the outer node grows with the child
/// (`size = max(childSize, minSize)`, `button_style_button.dart:695-703`)
/// instead of adding a stale inset derived from the minimum — the
/// re-audit B01 defect where an explicit small `minimum_width_dp`
/// inflated the footprint around wider content. No padding is baked in:
/// the offset belongs to the layout centring, not to the node's style.
#[must_use]
pub fn tap_target_outer_node(
    footprint_dp: f32,
    painted_min_width_dp: f32,
    painted_min_height_dp: f32,
) -> Node {
    let footprint = sanitise_extent(footprint_dp);
    let min_width = sanitise_extent(painted_min_width_dp).max(footprint);
    let min_height = sanitise_extent(painted_min_height_dp).max(footprint);
    Node {
        min_width: Val::Px(min_width),
        min_height: Val::Px(min_height),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_direction: FlexDirection::Row,
        ..Node::default()
    }
}

/// Returns `painted` unchanged except for a zeroed margin.
///
/// The painted surface must never reserve tap-target space as margin: in
/// Bevy the margin sits outside the node's pick rect, which is exactly
/// the dead-zone defect the outer/inner split exists to remove. The
/// footprint belongs to the outer node ([`tap_target_outer_node`]),
/// which floors at the tap target and centres this surface; every
/// other field (painted minima, padding, border, radii, gaps) passes
/// through untouched.
#[must_use]
pub const fn tap_target_inner_node(mut painted: Node) -> Node {
    painted.margin = UiRect::ZERO;
    painted
}

#[cfg(test)]
mod tests {
    use super::{footprint_inset, tap_target_inner_node, tap_target_outer_node};
    use bevy::ui::{AlignItems, JustifyContent, Node, UiRect, Val};

    #[test]
    fn footprint_inset_mirrors_flutters_input_padding() {
        // `button_style_button.dart:578-589` › `_InputPadding`: a 40 dp
        // painted surface in the padded 48 dp target (`kMinInteractiveDimension`)
        // is centred by 4 dp of padding per side.
        assert_eq!(footprint_inset(48.0, 40.0), 4.0);
        // Shrink-wrap: no footprint, no inset.
        assert_eq!(footprint_inset(0.0, 40.0), 0.0);
        // Painted surface at or above the footprint: no inset.
        assert_eq!(footprint_inset(48.0, 48.0), 0.0);
        assert_eq!(footprint_inset(48.0, 56.0), 0.0);
        // Compact density footprint (40 dp) around a 32 dp surface.
        assert_eq!(footprint_inset(40.0, 32.0), 4.0);
        // Odd shortfall halves exactly instead of rounding away.
        assert_eq!(footprint_inset(48.0, 41.0), 3.5);
    }

    #[test]
    fn footprint_inset_sanitises_invalid_extents() {
        // Invalid footprint ⇒ no footprint, no inset.
        assert_eq!(footprint_inset(f32::NAN, 40.0), 0.0);
        assert_eq!(footprint_inset(-48.0, 40.0), 0.0);
        assert_eq!(footprint_inset(f32::INFINITY, 40.0), 0.0);
        // Invalid painted extent ⇒ a 0 dp surface centred in the
        // footprint (offset = footprint / 2), never NaN.
        assert_eq!(footprint_inset(48.0, f32::NAN), 24.0);
        assert_eq!(footprint_inset(48.0, -8.0), 24.0);
    }

    #[test]
    fn outer_node_floors_at_the_footprint_and_centres_the_painted_child() {
        let outer = tap_target_outer_node(48.0, 40.0, 40.0);
        assert_eq!(outer.min_width, Val::Px(48.0));
        assert_eq!(outer.min_height, Val::Px(48.0));
        // No baked padding inset (re-audit B01): the 4 dp offset of a
        // 40 dp child in the 48 dp footprint comes from centring the
        // child in the floored outer box, like `_RenderInputPadding` —
        // never from padding derived from the painted minimum, which
        // would inflate the footprint when the content outgrows it.
        assert_eq!(outer.padding, UiRect::ZERO);
        assert_eq!(outer.align_items, AlignItems::Center);
        assert_eq!(outer.justify_content, JustifyContent::Center);
        // Margin stays zero: the footprint is the node's own border box,
        // never layout space outside the pick rect.
        assert_eq!(outer.margin, UiRect::ZERO);
    }

    #[test]
    fn outer_node_never_shrinks_below_a_larger_painted_surface() {
        // Baseline button: 64 dp painted minimum width already exceeds the
        // 48 dp footprint, so the outer floors at the painted minimum on
        // that axis and only the 40 dp height is floored up to 48.
        let outer = tap_target_outer_node(48.0, 64.0, 40.0);
        assert_eq!(outer.min_width, Val::Px(64.0));
        assert_eq!(outer.padding, UiRect::ZERO);
        assert_eq!(outer.min_height, Val::Px(48.0));
    }

    #[test]
    fn outer_node_shrink_wrap_is_exactly_the_painted_minimum() {
        let outer = tap_target_outer_node(0.0, 40.0, 32.0);
        assert_eq!(outer.min_width, Val::Px(40.0));
        assert_eq!(outer.min_height, Val::Px(32.0));
        assert_eq!(outer.padding, UiRect::ZERO);
    }

    #[test]
    fn inner_node_strips_margin_and_keeps_everything_else() {
        let painted = Node {
            margin: UiRect::all(Val::Px(4.0)),
            min_width: Val::Px(40.0),
            min_height: Val::Px(40.0),
            padding: UiRect::all(Val::Px(8.0)),
            ..Node::default()
        };
        let inner = tap_target_inner_node(painted);
        assert_eq!(inner.margin, UiRect::ZERO);
        assert_eq!(inner.min_width, Val::Px(40.0));
        assert_eq!(inner.min_height, Val::Px(40.0));
        assert_eq!(inner.padding, UiRect::all(Val::Px(8.0)));
    }
}

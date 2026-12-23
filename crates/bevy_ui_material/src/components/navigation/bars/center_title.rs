//! Flutter-true centring of a centre-aligned app-bar title (NAV-03).
//!
//! Flutter's `NavigationToolbar` centres the middle widget in the *full*
//! toolbar width and then clamps its start into the interval left by the
//! leading/trailing slots plus `middleSpacing`
//! (`widgets/navigation_toolbar.dart:130-157` in the Flutter SDK). The
//! crate keeps its in-flow flex body (so a long title clips inside the
//! body instead of painting over the actions) and a measured sync shifts
//! the body by the difference between that clamped start and the
//! remaining-space centre the flex layout produces (`Welle-2` plan WP-5).
//! Measurements come from the previous frame's `ComputedNode` sizes and
//! text layouts — the documented one-frame lag every `ComputedNode`
//! reader in this crate accepts; before the first layout (or in headless
//! hosts without `UiPlugin`) an estimated shift derived from the spawn-time slot
//! widths is used instead.

use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::system::Query;
use bevy::text::ComputedTextBlock;
use bevy::ui::{ComputedNode, Node, Val};

use super::app_bar::Md3AppBarState;

/// Slot entities of a centre-aligned app bar, stamped on the bar root at
/// spawn so the centre-title sync can measure the toolbar row without
/// walking the tree.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3AppBarSlots {
    /// Leading slot container, when the bar shows one.
    pub leading: Option<Entity>,
    /// Trailing slot container, when the bar shows one.
    pub trailing: Option<Entity>,
    /// Title body between the slots (the flex body holding the title).
    pub body: Entity,
    /// Spawn-time `titleSpacing` in dp. The sync derives every margin
    /// from this baseline instead of reading the (already shifted)
    /// margins back, which keeps the write-back idempotent.
    pub title_spacing_dp: f32,
    /// Spawn-time estimate of the leading slot width in dp
    /// (`leadingWidth`, default 56 when a leading slot is shown).
    pub estimated_leading_dp: f32,
    /// Spawn-time estimate of the trailing slot width in dp
    /// (`actionsPadding + 48 * trailing actions`, the standard M3
    /// action size).
    pub estimated_trailing_dp: f32,
    /// Whether the bar row is mirrored (RTL); shifts then apply in the
    /// mirrored direction.
    pub rtl: bool,
}

/// Returns `value` when finite and positive, else `0.0`.
fn sanitise_width(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

/// Effective middle width under Flutter's constraint
/// `maxWidth = max(total - leading - trailing - 2 * spacing, 0)`
/// (`navigation_toolbar.dart:131-135`): an over-wide title is laid out at
/// that cap and clips, so placement math uses the capped width.
fn effective_middle_width_dp(
    total_width_dp: f32,
    leading_width_dp: f32,
    trailing_width_dp: f32,
    title_width_dp: f32,
    spacing_dp: f32,
) -> f32 {
    let total = sanitise_width(total_width_dp);
    let leading = sanitise_width(leading_width_dp);
    let trailing = sanitise_width(trailing_width_dp);
    let spacing = sanitise_width(spacing_dp);
    let title = sanitise_width(title_width_dp);
    let available = 2.0f32.mul_add(-spacing, total - leading - trailing);
    title.min(available.max(0.0))
}

/// Start of the centred middle widget measured from the toolbar's start
/// edge, following Flutter's clamp
/// (`navigation_toolbar.dart:138-150`): centre in the full width, then
/// clamp into `[leading + spacing, total - trailing - title - spacing]`.
/// `leading_width_dp`/`trailing_width_dp` are the extents from the
/// toolbar edges to the slots' far edges (slot width plus the row's
/// start/end padding in the sync below).
fn centered_middle_start_dp(
    total_width_dp: f32,
    leading_width_dp: f32,
    trailing_width_dp: f32,
    title_width_dp: f32,
    spacing_dp: f32,
) -> f32 {
    let total = sanitise_width(total_width_dp);
    let leading = sanitise_width(leading_width_dp);
    let trailing = sanitise_width(trailing_width_dp);
    let spacing = sanitise_width(spacing_dp);
    let title = effective_middle_width_dp(
        total_width_dp,
        leading_width_dp,
        trailing_width_dp,
        title_width_dp,
        spacing_dp,
    );
    let desired = (total - title) * 0.5;
    let low = leading + spacing;
    let high = total - trailing - title - spacing;
    if desired < low {
        low
    } else if desired > high {
        high
    } else {
        desired
    }
}

/// Margin shift (toward the trailing edge) that moves the flex body's
/// remaining-space centre onto [`centered_middle_start_dp`]: the
/// difference between the clamped full-width start and the title start
/// the in-flow body (baseline margins of `spacing` on both sides)
/// produces.
fn center_title_shift_dp(
    total_width_dp: f32,
    leading_width_dp: f32,
    trailing_width_dp: f32,
    title_width_dp: f32,
    spacing_dp: f32,
) -> f32 {
    let total = sanitise_width(total_width_dp);
    let leading = sanitise_width(leading_width_dp);
    let trailing = sanitise_width(trailing_width_dp);
    let spacing = sanitise_width(spacing_dp);
    let title = effective_middle_width_dp(
        total_width_dp,
        leading_width_dp,
        trailing_width_dp,
        title_width_dp,
        spacing_dp,
    );
    let body_width = 2.0f32
        .mul_add(-spacing, total - leading - trailing)
        .max(0.0);
    let baseline_start = (body_width - title).mul_add(0.5, leading + spacing);
    let start = centered_middle_start_dp(
        total_width_dp,
        leading_width_dp,
        trailing_width_dp,
        title_width_dp,
        spacing_dp,
    );
    let shift = start - baseline_start;
    if shift.is_finite() { shift } else { 0.0 }
}

/// Pre-layout fallback shift: without a measured toolbar width or title
/// width the clamped start is unknowable, but the full-width centre
/// differs from the remaining-space centre by exactly
/// `(trailing - leading) / 2` (the symmetric row padding cancels), so
/// the estimated slot widths alone determine the shift.
fn fallback_center_title_shift_dp(estimated_leading_dp: f32, estimated_trailing_dp: f32) -> f32 {
    let shift =
        (sanitise_width(estimated_trailing_dp) - sanitise_width(estimated_leading_dp)) * 0.5;
    if shift.is_finite() { shift } else { 0.0 }
}

/// Measured width of `entity` in dp, converted through the computed
/// node's inverse scale factor like the scaffold/tab measurements.
/// Returns `None` when the node is unmeasured (no layout yet, or a
/// headless host without `UiPlugin`).
fn measured_width(entity: Entity, computed: &Query<&ComputedNode>) -> Option<f32> {
    let node = computed.get(entity).ok()?;
    let width = sanitise_width(node.size().x * node.inverse_scale_factor);
    (width > 0.0).then_some(width)
}

/// Measured width of a direct body child (title/subtitle), returning
/// `Some` once any child carries layout at all — a laid-out empty
/// title legitimately measures zero. The text nodes stretch to the
/// body width, so a shaped child's width comes from its text layout
/// instead of its node box; unshaped children fall back to their node
/// width. A child wider than the body (a host pinned an explicit width)
/// measures at the body width, where its middle is capped either way.
fn measured_middle_width(
    body: Entity,
    children: &Query<&Children>,
    computed: &Query<&ComputedNode>,
    blocks: &Query<&ComputedTextBlock>,
) -> Option<f32> {
    let kids = children.get(body).ok()?;
    let body_width = computed.get(body).map_or(0.0, |node| {
        sanitise_width(node.size().x * node.inverse_scale_factor)
    });
    let mut measured = None::<f32>;
    for child in kids.iter().copied() {
        let node = computed.get(child).ok();
        let inverse = node.map_or(1.0, |node| node.inverse_scale_factor);
        let node_width = node.map(|node| sanitise_width(node.size().x * inverse));
        let width = match (node_width, blocks.get(child)) {
            (Some(width), _) if width > body_width + 1.0 => body_width,
            (_, Ok(block)) => sanitise_width(block.buffer().width() * inverse),
            (Some(width), Err(_)) => width,
            (None, Err(_)) => continue,
        };
        measured = Some(measured.map_or(width, |current: f32| current.max(width)));
    }
    measured
}

/// Resolves a padding `Val` against the toolbar width (percentages are
/// relative to the row width in `bevy_ui`).
fn padding_extent(value: Val, total_width_dp: f32) -> f32 {
    match value {
        Val::Px(px) => sanitise_width(px),
        Val::Percent(percent) => sanitise_width(total_width_dp * percent * 0.01),
        _ => 0.0,
    }
}

/// Frame sync for centre-aligned app bars (NAV-03): reads the toolbar
/// row, slot, and title widths from the previous frame's
/// `ComputedNode`s, resolves the Flutter clamp, and writes the shift
/// onto the title body's baseline margins (`margin.left += shift`,
/// `margin.right -= shift` in LTR; mirrored in RTL). The body box keeps
/// its flex width, so a long title still clips inside the body instead
/// of painting over the actions. Hosts without a layout engine get the
/// estimated-slot fallback shift. Registered by `Md3NavigationPlugin`.
#[allow(
    clippy::too_many_arguments,
    reason = "sync carries the measurement queries it reads"
)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "re-exported through `bars` for the navigation plugin registration"
)]
pub(crate) fn sync_app_bar_center_title_system(
    bars: Query<(Entity, &Md3AppBarSlots)>,
    states: Query<&Md3AppBarState>,
    mut nodes: Query<&mut Node>,
    computed: Query<&ComputedNode>,
    blocks: Query<&ComputedTextBlock>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
) {
    let bars: Vec<(Entity, Md3AppBarSlots)> = bars
        .iter()
        .map(|(entity, slots)| (entity, *slots))
        .collect();
    for (root, slots) in bars {
        // Only centre-aligned bars centre in the full toolbar width;
        // every other variant keeps the spawn-time symmetric margins.
        if states
            .get(root)
            .is_ok_and(|state| !state.variant.is_centered())
        {
            continue;
        }
        let Ok(parent) = parents.get(slots.body) else {
            continue;
        };
        let row = parent.parent();
        // `title_spacing_dp(0)` is legitimate; only negative or
        // non-finite values (a corrupted component) sanitise to 0.
        let spacing = if slots.title_spacing_dp.is_finite() && slots.title_spacing_dp >= 0.0 {
            slots.title_spacing_dp
        } else {
            0.0
        };
        let total = measured_width(row, &computed);
        let shift = match (
            total,
            measured_middle_width(slots.body, &children, &computed, &blocks),
        ) {
            (Some(total_width), Some(title_width)) => {
                let row_padding = nodes.get(row).map_or((Val::Auto, Val::Auto), |node| {
                    (node.padding.left, node.padding.right)
                });
                let (start_padding, end_padding) = if slots.rtl {
                    (
                        padding_extent(row_padding.1, total_width),
                        padding_extent(row_padding.0, total_width),
                    )
                } else {
                    (
                        padding_extent(row_padding.0, total_width),
                        padding_extent(row_padding.1, total_width),
                    )
                };
                let leading_slot = slots
                    .leading
                    .and_then(|entity| measured_width(entity, &computed))
                    .unwrap_or_else(|| sanitise_width(slots.estimated_leading_dp));
                let trailing_slot = slots
                    .trailing
                    .and_then(|entity| measured_width(entity, &computed))
                    .unwrap_or_else(|| sanitise_width(slots.estimated_trailing_dp));
                center_title_shift_dp(
                    total_width,
                    start_padding + leading_slot,
                    end_padding + trailing_slot,
                    title_width,
                    spacing,
                )
            }
            _ => fallback_center_title_shift_dp(
                slots.estimated_leading_dp,
                slots.estimated_trailing_dp,
            ),
        };
        let physical_shift = if slots.rtl { -shift } else { shift };
        if let Ok(mut node) = nodes.get_mut(slots.body) {
            let left = spacing + physical_shift;
            let right = spacing - physical_shift;
            let unchanged = matches!(node.margin.left, Val::Px(value) if (value - left).abs() < 0.001)
                && matches!(node.margin.right, Val::Px(value) if (value - right).abs() < 0.001);
            if !unchanged {
                node.margin.left = Val::Px(left);
                node.margin.right = Val::Px(right);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{center_title_shift_dp, centered_middle_start_dp, fallback_center_title_shift_dp};

    /// Extents below are measured from the toolbar edges (row padding
    /// included), matching the sync's inputs.
    #[test]
    fn symmetric_slots_keep_the_title_centred() {
        // Flutter `navigation_toolbar.dart:143-151`: symmetric slots put
        // the full-width centre on the remaining-space centre already.
        let start = centered_middle_start_dp(400.0, 72.0, 72.0, 100.0, 16.0);
        assert!((start - 150.0).abs() < 0.001, "start {start}");
        let shift = center_title_shift_dp(400.0, 72.0, 72.0, 100.0, 16.0);
        assert!(shift.abs() < 0.001, "shift {shift}");
    }

    #[test]
    fn wider_trailing_slot_shifts_the_title_toward_the_trailing_edge() {
        // Leading extent 72 (16 pad + 56 slot), trailing extent 112
        // (16 pad + 2*48 actions): the remaining-space centre sits at
        // 180, the full-width centre at 200, so the body shifts by
        // (112 - 72) / 2 = 20 dp.
        let start = centered_middle_start_dp(400.0, 72.0, 112.0, 100.0, 16.0);
        assert!((start - 150.0).abs() < 0.001, "start {start}");
        let shift = center_title_shift_dp(400.0, 72.0, 112.0, 100.0, 16.0);
        assert!((shift - 20.0).abs() < 0.001, "shift {shift}");
    }

    #[test]
    fn title_start_clamps_at_the_leading_margin() {
        // A very wide leading slot (extent 216 incl. padding) leaves a
        // title of 40 dp starting no earlier than 216 + 16 = 232 from
        // the start edge, even though the full-width centre would put
        // it at 180.
        let start = centered_middle_start_dp(400.0, 216.0, 64.0, 40.0, 16.0);
        assert!((start - 232.0).abs() < 0.001, "start {start}");
        let shift = center_title_shift_dp(400.0, 216.0, 64.0, 40.0, 16.0);
        assert!((shift + 24.0).abs() < 0.001, "shift {shift}");
    }

    #[test]
    fn over_wide_title_is_capped_and_clips_in_place() {
        // Flutter caps the middle at `400 - 72 - 112 - 32 = 184`
        // (`navigation_toolbar.dart:131-135`); the capped title cannot
        // be centred further than the leading margin, so the body does
        // not move and the text clips inside it.
        let start = centered_middle_start_dp(400.0, 72.0, 112.0, 500.0, 16.0);
        assert!((start - 88.0).abs() < 0.001, "start {start}");
        let shift = center_title_shift_dp(400.0, 72.0, 112.0, 500.0, 16.0);
        assert!(shift.abs() < 0.001, "shift {shift}");
    }

    #[test]
    fn fallback_shift_uses_only_the_estimated_slots() {
        assert!((fallback_center_title_shift_dp(56.0, 96.0) - 20.0).abs() < 0.001);
        assert!((fallback_center_title_shift_dp(56.0, 48.0) + 4.0).abs() < 0.001);
        assert!(fallback_center_title_shift_dp(0.0, 0.0).abs() < 0.001);
    }
}

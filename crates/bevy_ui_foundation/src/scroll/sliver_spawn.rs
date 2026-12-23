//! Spawn helpers for [`super::sliver_view::CustomScrollView`].
//!
//! Covers the spacer node, the per-section containers inside it, and
//! the root scroll state seeded from the spawn-time totals (split
//! out of `sliver_view` for the code-size limit, WP-25-10).

use super::behavior::ScrollBehaviorSpawnFlags;
use super::config::AxisDirection;
use super::config::ScrollConfig;
use super::notifications::ScrollDirection;
use super::physics::ScrollAxis;
use super::sliver::Sliver;
use super::sliver::layout_sliver_sequence;
use super::sliver::sane_extent;
use super::sliver_centered::SliverOffsetMapping;
use super::sliver_centered::layout_sliver_sequence_centered;
use super::sliver_paint::SliverPaintOrder;
use super::sliver_paint::header_container_placement;
use super::sliver_paint::mirrored_main_offset;
use super::sliver_sync::SliverSectionPosition;
use super::sliver_sync::SliverViewportState;
use super::sliver_sync::cross_of;
use super::sliver_sync::reconcile_all_sections;
use super::sliver_sync::vec_with_main_cross;
use super::sliver_view::SliverSection;
use super::state::ScrollExtentsMeasured;
use super::state::ScrollViewState;
use super::view::ScrollContentWrapper;
use super::view::inject_builder_direction;
use super::view::resolve_spawn_config;
use super::virtual_common::main_of;
use super::virtual_common::main_vec;
use super::virtual_common::resolved_cache_extent_px as resolve_cache_extent_px;
use crate::core::UiStyle;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::ui::FlexDirection;
use bevy::ui::PositionType;
use bevy::ui::Val;
use bevy::ui::ZIndex;

/// Spawns the spacer carrying the total scroll extent along the
/// main axis; it doubles as the content wrapper (bouncing
/// overscroll paints through its transform, WP-3).
pub(super) fn spawn_sliver_spacer(
    commands: &mut Commands,
    root: Entity,
    horizontal: bool,
    total_extent: f32,
) -> Entity {
    let style = if horizontal {
        UiStyle {
            width: Val::Px(sane_extent(total_extent)),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            position_type: PositionType::Relative,
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
    } else {
        UiStyle {
            width: Val::Percent(100.0),
            height: Val::Px(sane_extent(total_extent)),
            flex_direction: FlexDirection::Column,
            position_type: PositionType::Relative,
            flex_shrink: 0.0,
            ..UiStyle::default()
        }
    };
    let spacer = style.spawn_node_entity(commands, Some(root));
    commands.entity(spacer).insert(ScrollContentWrapper);
    spacer
}

/// Spawns one absolute container per section inside the spacer and
/// returns them in sequence order.
///
/// Each container carries the paint-order [`ZIndex`] for its index
/// (WP-26-8/SCROLL-32) and, on a reversed axis, its mirrored spacer
/// slot (SCROLL-31); the per-frame sync recomputes both thereafter.
pub(super) fn spawn_section_containers(
    commands: &mut Commands,
    sections: &[SliverSection],
    spacer: Entity,
    axis: ScrollAxis,
    pinned_cross: f32,
    paint_order: SliverPaintOrder,
    reversed: bool,
) -> Vec<Entity> {
    let total_extent: f32 = sections
        .iter()
        .map(|section| section.scroll_extent(pinned_cross))
        .sum();
    let mut preceding = 0.0_f32;
    let mut containers = Vec::with_capacity(sections.len());
    for (index, section) in sections.iter().enumerate() {
        let main_extent = section.scroll_extent(pinned_cross);
        let style = UiStyle {
            position_type: PositionType::Absolute,
            flex_shrink: 0.0,
            ..UiStyle::default()
        };
        let container = style.spawn_node_entity(commands, Some(spacer));
        let main_offset_px = if reversed {
            mirrored_main_offset(preceding, main_extent, total_extent)
        } else {
            preceding
        };
        commands.entity(container).insert((
            SliverSectionPosition {
                main_offset_px,
                cross_offset_px: section.cross_leading_px(),
                main_extent_px: main_extent,
                cross_extent_px: pinned_cross,
                axis,
            },
            ZIndex(paint_order.z_index_for(index, sections.len())),
        ));
        preceding += main_extent;
        containers.push(container);
    }
    containers
}

/// Builds the root [`ScrollViewState`] for a spawned sliver
/// viewport in Flutter pixels (SCROLL-31/WP-28-1).
///
/// The legal range and offset come from the centered mapping, while
/// the painted window shift/maximum map the state onto the spacer
/// coordinates.
pub(super) fn sliver_scroll_state(
    axis: ScrollAxis,
    axis_direction: AxisDirection,
    initial_offset_px: f32,
    pinned_viewport: Vec2,
    show_scrollbar: bool,
    config: &ScrollConfig,
    behavior_spawn: ScrollBehaviorSpawnFlags,
    mapping: SliverOffsetMapping,
) -> ScrollViewState {
    let viewport_main = sane_extent(main_of(axis, pinned_viewport));
    let viewport_cross = sane_extent(cross_of(axis, pinned_viewport));
    let content_main = mapping.pixels_max + viewport_main;
    let mut state = ScrollViewState {
        axis,
        axis_direction,
        offset: main_vec(axis, initial_offset_px),
        min_extent: main_vec(axis, mapping.pixels_min),
        // The spacer is a builder-spawned content wrapper, so the
        // root joins the paint-mirrored treatment (SCROLL-04/WP-3)
        // when reversed: the main sync mirrors its own
        // `ScrollPosition` writes and never re-adopts them.
        flex_content: true,
        content_wrapper_base_flex: if axis == ScrollAxis::Horizontal {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        paint_window_shift: main_vec(axis, mapping.shift),
        paint_window_max: Some(main_vec(axis, mapping.paint_max)),
        content_extent: vec_with_main_cross(axis, content_main, viewport_cross),
        viewport_extent: vec_with_main_cross(axis, viewport_main, viewport_cross),
        show_scrollbar,
        auto_measure: false,
        physics: config.physics,
        deceleration_rate: config.deceleration_rate,
        always_scrollable: config.always_scrollable,
        measured_extents: ScrollExtentsMeasured {
            viewport_x: pinned_viewport.x > 0.0,
            viewport_y: pinned_viewport.y > 0.0,
            content_x: vec_with_main_cross(axis, content_main, viewport_cross).x > 0.0,
            content_y: vec_with_main_cross(axis, content_main, viewport_cross).y > 0.0,
        },
        last_notified_offset: main_vec(axis, initial_offset_px),
        behavior_spawn,
        behavior_spawn_config: Some(config.clone()),
        ..ScrollViewState::default()
    };
    state.apply_effective_physics(&config.effective_physics());
    state
}

/// Spawn-time bundle for [`initial_layout_and_reconcile`].
pub(super) struct InitialSliverLayout<'w, 'l, 'a, 's> {
    pub(super) commands: &'a mut Commands<'w, 'l>,
    pub(super) sections: &'s [SliverSection],
    pub(super) containers: &'s [Entity],
    pub(super) axis: ScrollAxis,
    pub(super) axis_direction: AxisDirection,
    pub(super) pinned_main: f32,
    pub(super) pinned_cross: f32,
    pub(super) cache_extent_px: Option<f32>,
    pub(super) initial_offset: f32,
    pub(super) center_index: Option<usize>,
    pub(super) anchor: f32,
    pub(super) state: &'a mut SliverViewportState,
}

/// Lays the sequence out once at spawn and reconciles the initial
/// materialized window under the pinned extents.
pub(super) fn initial_layout_and_reconcile(args: InitialSliverLayout<'_, '_, '_, '_>) {
    let InitialSliverLayout {
        commands,
        sections,
        containers,
        axis,
        axis_direction,
        pinned_main,
        pinned_cross,
        cache_extent_px,
        initial_offset,
        center_index,
        anchor,
        state,
    } = args;
    let drefs: Vec<&dyn Sliver> = sections.iter().map(|s| s as &dyn Sliver).collect();
    let cache = resolve_cache_extent_px(cache_extent_px, pinned_main);
    let layout = center_index.map_or_else(
        || {
            layout_sliver_sequence(
                &drefs,
                axis_direction,
                ScrollDirection::Idle,
                initial_offset,
                pinned_main,
                pinned_cross,
                cache,
            )
        },
        |center| {
            layout_sliver_sequence_centered(
                &drefs,
                center,
                anchor,
                axis_direction,
                ScrollDirection::Idle,
                initial_offset,
                pinned_main,
                pinned_cross,
                cache,
            )
        },
    );
    let mapping = SliverOffsetMapping::from_layout(&layout, center_index, anchor, pinned_main);
    let window_offset_px = mapping.window_for_pixels(initial_offset);
    state.last_layout = layout.clone();
    for (index, section_layout) in layout.sections.iter().enumerate() {
        if let Some(container) = containers.get(index).copied() {
            let cross_leading = sections
                .get(index)
                .map_or(0.0, SliverSection::cross_leading_px);
            // Persistent headers paint from the layout paint
            // position, not their scroll-space slot (the sync
            // pass recomputes this every frame; at spawn the
            // effective offset is still the actual one, through
            // padding layers too, in both growth directions,
            // SCROLL-33/WP-28-1). A reversed axis mirrors the final
            // placement inside the total extent (WP-26-8/SCROLL-31).
            let default_placement = (
                section_layout.spacer_offset_px,
                section_layout.geometry.scroll_extent,
            );
            let (raw_offset_px, main_extent_px) = sections
                .get(index)
                .and_then(|section| {
                    header_container_placement(section, section_layout, window_offset_px, None)
                })
                .unwrap_or(default_placement);
            let main_offset_px = if axis_direction.is_reversed() {
                mirrored_main_offset(raw_offset_px, main_extent_px, layout.total_scroll_extent)
            } else {
                raw_offset_px
            };
            commands.entity(container).insert(SliverSectionPosition {
                main_offset_px,
                cross_offset_px: cross_leading,
                main_extent_px,
                cross_extent_px: section_layout.constraints.cross_axis_extent,
                axis,
            });
        }
    }
    reconcile_all_sections(
        commands,
        sections,
        &layout,
        window_offset_px - cache,
        window_offset_px + pinned_main + cache,
        axis,
        axis_direction.is_reversed(),
        &mut state.sections,
    );
}

/// Resolves the spawn-time [`ScrollConfig`] and inheritance flags
/// for a `CustomScrollView` (split out of `spawn_into` for the
/// function-size limit, WP-26-8).
///
/// The builder direction is always explicit: the viewport state
/// derives its axis direction from the builder field at spawn, so an
/// inherited resource direction must not clobber the resolved config
/// (and with it the main sync's mirrored paint) on frame one.
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "builder spawn flags mirrored into the inheritance markers"
)]
pub(super) fn resolve_sliver_spawn_config(
    config: Option<ScrollConfig>,
    physics: Option<super::physics::ScrollPhysics>,
    axis_direction: AxisDirection,
    scrollbar_always_scrollable: bool,
    scrollbar_set: bool,
    overscroll_set: bool,
) -> (ScrollConfig, ScrollBehaviorSpawnFlags) {
    let behavior_spawn = ScrollBehaviorSpawnFlags::for_builder(
        config.is_some(),
        physics.is_some(),
        false,
        false,
        false,
        scrollbar_set,
        true,
        false,
        overscroll_set,
    );
    let mut config = resolve_spawn_config(
        config,
        physics.unwrap_or(super::physics::ScrollPhysics::Clamping),
        physics.is_some(),
        super::physics::ScrollDecelerationRate::Normal,
        false,
        scrollbar_always_scrollable,
        false,
    );
    // The builder direction must survive the main sync's config
    // materialization (`axis_direction_for` stamps the state from
    // the config on the spawn frame), exactly like `ScrollView`'s
    // injection (WP-26-8/SCROLL-31).
    inject_builder_direction(
        &mut config,
        Some(axis_direction.is_reversed()),
        Some(axis_direction),
    );
    (config, behavior_spawn)
}

/// Computes the spawn-time painted `ScrollPosition` main value from
/// the initial pixels offset (the centered mapping's clamped window
/// start, mirrored on a reversed axis).
#[must_use]
pub(super) fn sliver_paint_offset(
    state: &ScrollViewState,
    axis: ScrollAxis,
    initial_offset_px: f32,
) -> f32 {
    let painted = state.mirror_scroll_position(main_vec(axis, initial_offset_px));
    main_of(axis, painted)
}
